//! Tests of `send` and `send_line`: a request reaches a bound server, and nothing waits.

use super::server::{TOKEN, served};
use super::show::show;
use crate::center_control::send::*;
use crate::center_control::server::Server;
use crate::center_control::token::socket_path;
use crate::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_common::temp_path::TempPath;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[test]
fn send_reaches_a_bound_server() {
    let dir = TempPath::dir("cc-send");
    let server = Server::bind(&dir, TOKEN).unwrap();
    assert!(send_line(&dir, TOKEN, "show sound\n"));
    assert_eq!(served(&server), vec!["show sound\n".to_string()]);
    assert!(served(&server).is_empty(), "nothing is left to accept");
}

#[test]
fn send_to_nobody_is_false_at_once() {
    let dir = TempPath::dir("cc-nobody");
    let t = Instant::now();
    assert!(!send_line(&dir, TOKEN, "show sound\n"));
    assert!(t.elapsed() < Duration::from_millis(50));
}

/// A listener with a backlog of 1 that never accepts: the third connect finds it full.
#[test]
fn send_never_waits_on_a_full_backlog() {
    let dir = TempPath::dir("cc-full");
    let path = socket_path(&dir, TOKEN);
    // SAFETY: socket(2), then bind/listen with a zeroed `sockaddr_un` filled within bounds.
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
        assert!(fd >= 0);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (d, s) in addr.sun_path.iter_mut().zip(path.as_os_str().as_bytes()) {
            *d = *s as libc::c_char;
        }
        assert_eq!(libc::bind(fd, (&raw const addr).cast(), size_of::<libc::sockaddr_un>() as libc::socklen_t), 0);
        assert_eq!(libc::listen(fd, 1), 0);
        let (tx, rx) = std::sync::mpsc::channel();
        let d = dir.to_path_buf();
        std::thread::spawn(move || {
            let sent: Vec<bool> = (0..3).map(|_| send_line(&d, TOKEN, "show sound\n")).collect();
            let _ = tx.send(sent);
        });
        let sent = rx.recv_timeout(Duration::from_secs(1)).expect("send waited on a full backlog");
        assert!(!sent.iter().all(|s| *s), "the backlog filled: {sent:?}");
        libc::close(fd);
    }
}

#[test]
fn many_back_to_back_sends_are_all_served() {
    let dir = TempPath::dir("cc-many");
    let server = Server::bind(&dir, TOKEN).unwrap();
    // Under the listen backlog: connects return at once, nothing is read yet.
    for _ in 0..100 {
        assert!(send_line(&dir, TOKEN, "show sound\n"));
    }
    assert_eq!(served(&server).len(), 100, "one readable event empties the queue");
}

#[test]
fn send_reaches_a_bound_server_as_a_show() {
    let dir = TempPath::dir("cc-show");
    let server = Server::bind(&dir, TOKEN).unwrap();
    let s = show("network", Some(CenterThen::Tool("nmtui".into())));
    assert!(send(&dir, TOKEN, &s));
    let mut out = Vec::new();
    server.serve(&mut out);
    assert_eq!(out, vec![s]);
}

/// A listener bound on the `sun_path` bytes given, the whole array counted in the address: no
/// terminating zero is needed, and all zeros is an abstract name.
fn listener(sun_path: &[u8]) -> OwnedFd {
    // SAFETY: socket(2), then bind/listen with a zeroed `sockaddr_un` filled within bounds; the
    // descriptor is wrapped at once.
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
        assert!(fd >= 0);
        let owned = OwnedFd::from_raw_fd(fd);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (d, s) in addr.sun_path.iter_mut().zip(sun_path) {
            *d = *s as libc::c_char;
        }
        let len = size_of::<libc::sockaddr_un>() as libc::socklen_t;
        assert_eq!(libc::bind(owned.as_raw_fd(), (&raw const addr).cast(), len), 0);
        assert_eq!(libc::listen(owned.as_raw_fd(), 8), 0);
        owned
    }
}

fn sun_path_len() -> usize {
    // SAFETY: an all-zero `sockaddr_un` is a valid value.
    let addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_path.len()
}

/// A path in `dir` of exactly `len` bytes.
fn path_of_len(dir: &Path, len: usize) -> PathBuf {
    let used = dir.as_os_str().as_bytes().len() + 1;
    assert!(used < len, "the temporary directory's path is too long for this test");
    dir.join("s".repeat(len - used))
}

#[test]
fn an_empty_path_connects_to_nothing() {
    // An empty path copied into the address would name the all-zero abstract socket.
    let _listener = listener(&[]);
    assert!(connect_now(Path::new("")).is_none());
}

#[test]
fn a_path_with_no_room_for_its_end_is_refused() {
    let dir = TempPath::dir("cc-len");
    let max = sun_path_len();
    // Fills `sun_path`: the kernel would take it, and a longer path cut to it.
    let full = path_of_len(&dir, max);
    let _full = listener(full.as_os_str().as_bytes());
    assert!(connect_now(&full).is_none(), "exactly at the limit");
    assert!(connect_now(&path_of_len(&dir, max + 1)).is_none(), "one over it");
    let fits = path_of_len(&dir, max - 1);
    let _fits = listener(fits.as_os_str().as_bytes());
    assert!(connect_now(&fits).is_some(), "one byte under it");
}
