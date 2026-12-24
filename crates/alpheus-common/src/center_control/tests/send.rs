//! Tests of `send` and `send_line`: a request reaches a bound server, and nothing waits.

use super::server::{TOKEN, served};
use super::show::show;
use crate::center_control::send::*;
use crate::center_control::server::Server;
use crate::center_control::token::socket_path;
use crate::launcher_ipc::verbs::center::then::CenterThen;
use crate::temp_path::TempPath;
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
        for (d, s) in addr.sun_path.iter_mut().zip(std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str())) {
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
