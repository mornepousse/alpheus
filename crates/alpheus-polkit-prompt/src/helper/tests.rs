//! Tests of the helper session: socketpairs for the socket form, `sh` scripts for the setuid form.

use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("alpheus-helper-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("helper.sh");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Spawns, retrying while another test's fork still holds the script's write fd (ETXTBSY).
fn spawn(path: &Path, user: &str, cookie: &str) -> io::Result<HelperSession> {
    for _ in 0..50 {
        match HelperSession::spawn_setuid(path, user, cookie) {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) => std::thread::sleep(Duration::from_millis(20)),
            other => return other,
        }
    }
    HelperSession::spawn_setuid(path, user, cookie)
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
    fs::remove_dir_all(dir).unwrap();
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
    drop(peer);
    let got = s.read_available();
    assert!(got == [HelperLine::EchoOn("Code: ".into()), HelperLine::Failure]);
    assert!(s.read_available().is_empty());
}

#[test]
fn success_then_eof_is_not_also_a_failure() {
    let (mut s, mut peer) = pair("alice", "c");
    peer.write_all(b"SUCCESS\n").unwrap();
    drop(peer);
    assert!(s.read_available() == [HelperLine::Success]);
}

#[test]
fn a_missing_socket_falls_back_to_setuid() {
    let dir = scratch("fallback");
    let sh = script(&dir, "read c\necho SUCCESS");
    let paths = HelperPaths { socket: Some(dir.join("no-such.socket")), setuid: Some(sh) };
    let mut s = HelperSession::open(&paths, "alice", "c").unwrap();
    assert!(until_end(&mut s).contains(&HelperLine::Success));
    drop(s);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn neither_form_is_not_found() {
    let paths = HelperPaths { socket: None, setuid: None };
    let err = HelperSession::open(&paths, "alice", "c").err().unwrap();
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
