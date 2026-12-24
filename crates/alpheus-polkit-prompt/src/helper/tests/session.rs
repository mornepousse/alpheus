//! Tests of the helper session: socketpairs for the socket form, `sh` scripts for the setuid form.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

use alpheus_common::polkit_request::probe::HelperPaths;

use crate::helper::line::HelperLine;
use crate::helper::session::{HelperSession, reap};

/// A scratch directory removed when the test ends, pass or fail.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("alpheus-helper-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("helper.sh");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Runs `attempt`, retrying while another test's fork still holds the script's write fd (ETXTBSY).
fn retrying<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..50 {
        match attempt() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) => std::thread::sleep(Duration::from_millis(20)),
            other => return other,
        }
    }
    attempt()
}

fn spawn(path: &Path, user: &str, cookie: &str) -> io::Result<HelperSession> {
    retrying(|| HelperSession::spawn_setuid(path, user, cookie))
}

fn open(paths: &HelperPaths, user: &str, cookie: &str) -> io::Result<HelperSession> {
    retrying(|| HelperSession::open(paths, user, cookie))
}

fn wait_readable(s: &HelperSession) {
    let mut p = libc::pollfd { fd: std::os::fd::AsRawFd::as_raw_fd(&s.read_fd()), events: libc::POLLIN, revents: 0 };
    // SAFETY: `p` is one valid pollfd and the count says so.
    unsafe { libc::poll(&mut p, 1, 5000) };
}

/// Reads until a `SUCCESS` or `FAILURE` shows up (five seconds at most).
fn until_end(s: &mut HelperSession) -> Vec<HelperLine> {
    let start = Instant::now();
    let mut all = Vec::new();
    while start.elapsed() < Duration::from_secs(5) {
        wait_readable(s);
        all.extend(s.read_available());
        if all.iter().any(|l| *l == HelperLine::Success || *l == HelperLine::Failure) {
            break;
        }
    }
    all
}

fn read_line(peer: &mut UnixStream) -> String {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    while peer.read(&mut b).unwrap() == 1 {
        out.push(b[0]);
        if b[0] == b'\n' {
            break;
        }
    }
    String::from_utf8(out).unwrap()
}

fn pair(user: &str, cookie: &str) -> (HelperSession, UnixStream) {
    let (a, b) = UnixStream::pair().unwrap();
    (HelperSession::over_socket(a, user, cookie).unwrap(), b)
}

/// Ends the peer's side for good. A plain drop is not enough: a sibling test's fork, between its
/// `fork` and its `exec`, holds a copy of every descriptor, so the session would see `WouldBlock`
/// instead of EOF; `shutdown` acts on the socket itself.
fn hang_up(peer: UnixStream) {
    peer.shutdown(std::net::Shutdown::Write).unwrap();
}

#[test]
fn socket_handshake_is_user_then_cookie() {
    let (_session, mut peer) = pair("alice", "c00kie");
    assert_eq!(read_line(&mut peer), "alice\n");
    assert_eq!(read_line(&mut peer), "c00kie\n");
}

#[test]
fn setuid_handshake_passes_the_user_as_argument_and_the_cookie_on_stdin() {
    let dir = scratch("handshake");
    let sh = script(&dir, &format!("echo \"$1\" > {d}/user\nread c\necho \"$c\" > {d}/cookie\necho SUCCESS", d = dir.display()));
    let mut s = spawn(&sh, "alice", "c00kie").unwrap();
    assert!(until_end(&mut s).contains(&HelperLine::Success));
    assert_eq!(fs::read_to_string(dir.join("user")).unwrap(), "alice\n");
    assert_eq!(fs::read_to_string(dir.join("cookie")).unwrap(), "c00kie\n");
    drop(s);
}

#[test]
fn a_conversation_reaches_success() {
    let (mut s, mut peer) = pair("alice", "c");
    read_line(&mut peer);
    read_line(&mut peer);
    peer.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    let got = s.read_available();
    assert!(got == [HelperLine::EchoOff("Password: ".into())]);
    s.respond(b"pw").unwrap();
    assert_eq!(read_line(&mut peer), "pw\n");
    peer.write_all(b"SUCCESS\n").unwrap();
    assert!(s.read_available() == [HelperLine::Success]);
}

#[test]
fn a_wrong_answer_ends_in_failure() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    s.read_available();
    s.respond(b"nope").unwrap();
    peer.write_all(b"FAILURE\n").unwrap();
    assert!(s.read_available() == [HelperLine::Failure]);
}

#[test]
fn info_and_error_lines_come_through() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"PAM_TEXT_INFO touch the key\nPAM_ERROR_MSG try again\n").unwrap();
    let got = s.read_available();
    assert!(got == [HelperLine::Info("touch the key".into()), HelperLine::Error("try again".into())]);
}

#[test]
fn eof_mid_conversation_is_a_failure() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"PAM_PROMPT_ECHO_ON Code: \n").unwrap();
    hang_up(peer);
    let got = s.read_available();
    assert!(got == [HelperLine::EchoOn("Code: ".into()), HelperLine::Failure]);
    assert!(s.read_available().is_empty());
}

#[test]
fn success_then_eof_is_not_also_a_failure() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"SUCCESS\n").unwrap();
    hang_up(peer);
    assert!(s.read_available() == [HelperLine::Success]);
}

#[test]
fn a_missing_socket_falls_back_to_setuid() {
    let dir = scratch("fallback");
    let sh = script(&dir, "read c\necho SUCCESS");
    let paths = HelperPaths { socket: Some(dir.join("no-such.socket")), setuid: Some(sh) };
    let mut s = open(&paths, "alice", "c").unwrap();
    assert!(until_end(&mut s).contains(&HelperLine::Success));
    drop(s);
}

#[test]
fn neither_form_is_not_found() {
    let paths = HelperPaths { socket: None, setuid: None };
    let err = open(&paths, "alice", "c").err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
}

#[test]
fn asked_is_false_until_a_prompt_line() {
    let (mut s, mut peer) = pair("alice", "c");
    assert!(!s.asked());
    peer.write_all(b"PAM_TEXT_INFO hello\n").unwrap();
    s.read_available();
    assert!(!s.asked());
    peer.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    s.read_available();
    assert!(s.asked());
}

#[test]
fn a_user_or_cookie_with_a_newline_is_refused() {
    let (a, _b) = UnixStream::pair().unwrap();
    assert!(HelperSession::over_socket(a, "al\nice", "c").is_err());
}

#[test]
fn lines_after_the_verdict_are_dropped() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"SUCCESS\nPAM_ERROR_MSG x\n").unwrap();
    assert!(s.read_available() == [HelperLine::Success]);
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"PAM_TEXT_INFO a\nFAILURE\nPAM_PROMPT_ECHO_OFF p\n").unwrap();
    assert!(s.read_available() == [HelperLine::Info("a".into()), HelperLine::Failure]);
    assert!(!s.asked(), "a prompt after the verdict was never asked");
}

/// True once `pid` is no longer our child, i.e. it was waited for.
fn reaped(pid: i32) -> bool {
    let mut status = 0;
    // SAFETY: waitpid on a pid with a valid status pointer; WNOHANG never blocks.
    let r = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
    r == -1 && io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD)
}

#[test]
fn a_released_setuid_helper_is_reaped() {
    let dir = scratch("reap");
    // Waits for its stdin to close, as the real helper does, then exits.
    let sh = script(&dir, &format!("echo $$ > {d}/pid\nread c\ncat > /dev/null", d = dir.display()));
    let s = spawn(&sh, "alice", "c").unwrap();
    let start = Instant::now();
    while !dir.join("pid").exists() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    let pid: i32 = fs::read_to_string(dir.join("pid")).unwrap().trim().parse().unwrap();
    let mut kids: Vec<Child> = s.release().into_iter().collect();
    while !kids.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5), "the helper never ended");
        reap(&mut kids);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(reaped(pid), "the helper is still a zombie");
}
