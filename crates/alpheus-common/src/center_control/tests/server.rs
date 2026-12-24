//! Tests of the server: its socket file, its peers and the lines it reads.

use crate::center_control::send::send_line;
use crate::center_control::server::*;
use crate::center_control::show::MAX_LINE;
use crate::center_control::token::socket_path;
use crate::temp_path::TempPath;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

pub(super) const TOKEN: &str = "4242-1";

pub(super) fn served(server: &Server) -> Vec<String> {
    let mut out = Vec::new();
    server.lines(&mut out);
    out
}

#[test]
fn server_drop_removes_its_socket() {
    let dir = TempPath::dir("cc-drop");
    let server = Server::bind(&dir, TOKEN).unwrap();
    assert!(socket_path(&dir, TOKEN).exists());
    drop(server);
    assert!(!socket_path(&dir, TOKEN).exists());
}

#[test]
fn a_replaced_server_does_not_remove_its_successor_s_socket() {
    let dir = TempPath::dir("cc-replaced");
    let a = Server::bind(&dir, TOKEN).unwrap();
    // The same token again (a restarted daemon can repeat `<pid>-<counter>`): B replaces A's file.
    let b = Server::bind(&dir, TOKEN).unwrap();
    drop(a);
    assert!(socket_path(&dir, TOKEN).exists(), "A's drop left B's socket alone");
    assert!(send_line(&dir, TOKEN, "show sound\n"));
    assert_eq!(served(&b), vec!["show sound\n".to_string()]);
}

#[test]
fn bind_keeps_the_directory_owner_only_and_replaces_a_stale_socket() {
    let dir = TempPath::new("cc-mode");
    fs::create_dir_all(&*dir).unwrap();
    fs::set_permissions(&*dir, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(socket_path(&dir, TOKEN), b"stale").unwrap();
    let _server = Server::bind(&dir, TOKEN).unwrap();
    assert_eq!(fs::metadata(&*dir).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(send_line(&dir, TOKEN, "show sound\n"));
}

#[test]
fn a_peer_of_another_uid_is_not_served() {
    let dir = TempPath::dir("cc-peer");
    let _server = Server::bind(&dir, TOKEN).unwrap();
    let s = UnixStream::connect(socket_path(&dir, TOKEN)).unwrap();
    // SAFETY: geteuid(2) takes nothing.
    let me = unsafe { libc::geteuid() };
    assert!(peer_is(&s, me));
    assert!(!peer_is(&s, me.wrapping_add(1)));
}

#[test]
fn a_silent_writer_is_dropped_and_does_not_stall_the_others() {
    let dir = TempPath::dir("cc-silent");
    let server = Server::bind(&dir, TOKEN).unwrap();
    let _silent = UnixStream::connect(socket_path(&dir, TOKEN)).unwrap();
    assert!(send_line(&dir, TOKEN, "show sound\n"));
    assert_eq!(served(&server), vec!["show sound\n".to_string()]);
}

#[test]
fn a_line_without_an_end_is_dropped() {
    let dir = TempPath::dir("cc-endless");
    let server = Server::bind(&dir, TOKEN).unwrap();
    let mut s = UnixStream::connect(socket_path(&dir, TOKEN)).unwrap();
    s.write_all(&[b'a'; 200]).unwrap();
    // 65 bytes without a newline are read and kept: decode refuses them (too long).
    let lines = served(&server);
    assert!(!lines.is_empty(), "the over-long line is read and kept, for decode to refuse");
    assert!(lines.iter().all(|l| l.len() > MAX_LINE));
}

#[test]
fn a_writer_dripping_bytes_does_not_stretch_the_wait() {
    let dir = TempPath::dir("cc-drip");
    let server = Server::bind(&dir, TOKEN).unwrap();
    let mut s = UnixStream::connect(socket_path(&dir, TOKEN)).unwrap();
    let drip = std::thread::spawn(move || {
        for _ in 0..50 {
            if s.write_all(b"t").is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    });
    let t = Instant::now();
    assert!(served(&server).is_empty());
    assert!(t.elapsed() < Duration::from_millis(100), "one deadline for the whole line: {:?}", t.elapsed());
    drip.join().unwrap();
}
