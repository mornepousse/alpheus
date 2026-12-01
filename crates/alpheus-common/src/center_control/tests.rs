use super::*;
use crate::temp_path::TempPath;
use std::io::Write;

const TOKEN: &str = "4242-1";

fn served(server: &Server) -> Vec<String> {
    let mut out = Vec::new();
    server.lines(&mut out);
    out
}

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
fn a_held_busy_is_seen_and_freed_on_drop() {
    let dir = TempPath::dir("cc-busy");
    assert!(!is_busy(&dir, TOKEN), "no file is not busy");
    let busy = Busy::hold(&dir, TOKEN).unwrap();
    assert!(is_busy(&dir, TOKEN));
    assert!(Busy::hold(&dir, TOKEN).is_err(), "one holder");
    drop(busy);
    assert!(!is_busy(&dir, TOKEN));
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
fn hold_keeps_the_directory_owner_only() {
    let dir = TempPath::new("cc-hold-mode");
    fs::create_dir_all(&*dir).unwrap();
    fs::set_permissions(&*dir, fs::Permissions::from_mode(0o755)).unwrap();
    let _busy = Busy::hold(&dir, TOKEN).unwrap();
    assert_eq!(fs::metadata(&*dir).unwrap().permissions().mode() & 0o777, 0o700);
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
fn a_bad_token_names_no_path() {
    for t in ["../x", "", "1", "1-", "-1", "1-2-3", "a-1", "1-2/3", "123456789012345-123456789"] {
        assert!(!token_ok(t), "{t:?}");
    }
    assert!(token_ok("4242-1"));
    let dir = TempPath::dir("cc-token");
    assert!(Server::bind(&dir, "../x").is_err());
    assert!(Busy::hold(&dir, "../x").is_err());
    assert!(!send_line(&dir, "../x", "show sound\n"));
    assert!(!is_busy(&dir, "../x"));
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

fn show(tab: &str, then: Option<CenterThen>) -> Show {
    Show { tab: tab.into(), then }
}

#[test]
fn show_round_trips() {
    for s in [
        show("sound", None),
        show("diagnostics", Some(CenterThen::Preset("slow-boot".into()))),
        show("network", Some(CenterThen::Tool("nmtui".into()))),
    ] {
        assert_eq!(decode(&encode(&s)), Some(s));
    }
    assert_eq!(encode(&show("sound", None)), "show sound\n");
    assert_eq!(encode(&show("a", Some(CenterThen::Tool("b".into())))), "show a tool=b\n");
}

#[test]
fn show_refuses_long_or_odd_lines() {
    let long = format!("show {}\n", "a".repeat(80));
    for l in [
        "",
        "show",
        "show \n",
        "toggle\n",
        "show sound extra\n",
        "show sound preset=\n",
        "show sound foo=x\n",
        "show  sound\n",
        "show sound\tx\n",
        "show So/und\n",
        "show sound preset=a b\n",
        &long,
    ] {
        assert_eq!(decode(l), None, "{l:?}");
    }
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
