//! Tests of the prompt child: `sh` scripts in a scratch directory, never the real prompt.

use super::*;
use alpheus_common::polkit_request::{self, identity::Identity, probe::HelperPaths};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

/// A scratch directory removed when the test ends, pass or fail.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("alpheus-polkit-prompt-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

fn script(dir: &Scratch, body: &str) -> PathBuf {
    let path = dir.0.join("prompt.sh");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn request() -> Request {
    Request {
        cookie: "cookie-1".into(),
        message: "Run it".into(),
        identities: vec![Identity::User(1000), Identity::Group(10)],
        helper: HelperPaths { socket: Some("/run/polkit/agent-helper.socket".into()), setuid: None },
    }
}

/// Starts, retrying while another test's fork still holds the script's write fd (ETXTBSY).
fn start(path: &Path, request: &Request) -> io::Result<Prompt> {
    for _ in 0..50 {
        match Prompt::start(path, request) {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) => std::thread::sleep(Duration::from_millis(20)),
            other => return other,
        }
    }
    Prompt::start(path, request)
}

/// Waits (five seconds at most) for the pidfd to turn readable: true when the child ended.
fn ended(p: &Prompt) -> bool {
    let mut fd = libc::pollfd { fd: p.pidfd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: `fd` is one valid pollfd and the count says so.
    unsafe { libc::poll(&mut fd, 1, 5000) > 0 }
}

/// Waits for `path` to hold something, five seconds at most.
fn wait_for(path: &Path) -> Vec<u8> {
    for _ in 0..250 {
        if let Ok(b) = fs::read(path)
            && !b.is_empty()
        {
            return b;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Vec::new()
}

#[test]
fn a_prompt_gets_the_request_on_stdin_and_no_argument() {
    let dir = scratch("stdin");
    let argc = dir.0.join("argc");
    let input = dir.0.join("input");
    let path =
        script(&dir, &format!("echo $# > {a}.tmp; mv {a}.tmp {a}; cat > {i}.tmp; mv {i}.tmp {i}", a = argc.display(), i = input.display()));
    let p = start(&path, &request()).unwrap();
    assert!(ended(&p));
    assert_eq!(p.reap(), PromptOutcome::Authenticated);
    assert_eq!(String::from_utf8(wait_for(&argc)).unwrap().trim(), "0");
    let got = polkit_request::decode::decode(&wait_for(&input)).unwrap();
    assert!(got == request());
}

#[test]
fn stop_ends_the_prompt_and_reap_says_failed() {
    let dir = scratch("stop");
    let path = script(&dir, "exec sleep 30");
    let p = start(&path, &request()).unwrap();
    p.stop();
    let done = ended(&p);
    if !done {
        // The guard: never leave a sleeper behind when stop did nothing.
        // SAFETY: `p.pid` is the child this test started.
        unsafe { libc::kill(p.pid, libc::SIGKILL) };
    }
    assert!(done, "stop must end the prompt");
    assert_eq!(p.reap(), PromptOutcome::Failed, "killed by a signal");
}

#[test]
fn an_exit_status_comes_back() {
    let dir = scratch("status");
    let path = script(&dir, "exit 1");
    let p = start(&path, &request()).unwrap();
    assert!(ended(&p));
    assert_eq!(p.reap(), PromptOutcome::Cancelled);
}

#[test]
fn a_prompt_is_not_born_with_the_resident_signals_blocked() {
    // The resident blocks SIGTERM for its signalfd; the child must not inherit that.
    // SAFETY: a sigset built and applied to this test's thread only, restored below.
    let old = unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        let mut old: libc::sigset_t = std::mem::zeroed();
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, &mut old);
        old
    };
    let dir = scratch("mask");
    let path = script(&dir, "exec sleep 30");
    let p = start(&path, &request());
    // SAFETY: restores the mask saved above.
    unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &old, std::ptr::null_mut()) };
    let p = p.unwrap();
    p.stop();
    let done = ended(&p);
    if !done {
        // SAFETY: `p.pid` is the child this test started.
        unsafe { libc::kill(p.pid, libc::SIGKILL) };
    }
    assert!(done, "SIGTERM must reach the prompt");
    assert_eq!(p.reap(), PromptOutcome::Failed);
}

#[test]
fn a_prompt_dies_with_the_thread_that_started_it() {
    // A resident that crashes skips its drops: the card must not outlive it and keep the keyboard.
    // The parent-death signal follows the thread that forked, so a short-lived thread stands in
    // for the resident's end without killing the test process.
    let dir = scratch("orphan");
    let path = script(&dir, "exec sleep 30");
    let pid = std::thread::spawn(move || {
        let p = start(&path, &request()).unwrap();
        let pid = p.pid;
        std::mem::forget(p); // no drop: as if the resident had crashed
        pid
    })
    .join()
    .unwrap();
    let mut status: c_int = 0;
    let mut gone = false;
    for _ in 0..250 {
        // SAFETY: `status` is a valid out pointer; `pid` is this test's own child.
        if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } == pid {
            gone = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if !gone {
        // The guard: never leave a sleeper behind.
        // SAFETY: `pid` is the child this test started and has not reaped.
        unsafe {
            libc::kill(pid, libc::SIGKILL);
            libc::waitpid(pid, &mut status, 0);
        }
    }
    assert!(gone, "the prompt must end when its starter goes");
    assert_eq!(ExitStatus::from_raw(status).signal(), Some(libc::SIGTERM), "a SIGTERM, so the card can let go");
}

#[test]
fn a_missing_binary_is_an_error() {
    let dir = scratch("missing");
    assert!(Prompt::start(&dir.0.join("nope"), &request()).is_err());
}

#[test]
fn dropping_a_running_prompt_ends_it() {
    let dir = scratch("drop");
    let path = script(&dir, "exec sleep 30");
    let p = start(&path, &request()).unwrap();
    let pid = p.pid;
    drop(p);
    // SAFETY: signal 0 only probes; the pid was reaped by the drop, so it must be gone.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
}
