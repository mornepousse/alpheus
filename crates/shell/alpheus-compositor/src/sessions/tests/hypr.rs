use crate::sessions::hypr::fake::FakeHyprland;
use crate::sessions::hypr::*;
use std::io;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const DELAY: Duration = Duration::from_secs(5);

#[test]
fn four_fixed_read_only_requests() {
    // Guardrail: only these four JSON reads go out on .socket.sock.
    let texts: Vec<&str> = Request::ALL.iter().map(|r| r.text()).collect();
    assert_eq!(texts, ["j/monitors", "j/workspaces", "j/clients", "j/activewindow"]);
}

#[test]
fn no_delay_when_nothing_pending() {
    assert_eq!(read_delay(false), None, "no wakeup for nothing");
    assert_eq!(read_delay(true), Some(CALM));
}

#[test]
fn session_publishes_state_then_follows_stream() {
    let f = FakeHyprland::start("follows");
    let (tx, rx) = mpsc::channel();
    let d = f.directory.clone();
    let h = std::thread::spawn(move || session(&d, &mut |e| tx.send(e).is_ok()));
    let e0 = rx.recv_timeout(DELAY).unwrap();
    assert_eq!(e0.workspaces.len(), 3);
    assert_eq!(f.requests().len(), 4);
    f.write("activewindow>>Alacritty,~/projets — zsh\n");
    assert_eq!(rx.recv_timeout(DELAY).unwrap().window.unwrap().class, "Alacritty");
    f.write("openwindow>>583d9c8a1b20,2,Alacritty,~\n");
    let _ = rx.recv_timeout(DELAY).unwrap(); // state reread
    assert_eq!(f.requests().len(), 8, "a full reread after a structure event");
    for r in f.requests() {
        assert!(Request::ALL.iter().any(|q| q.text() == r), "request outside the list: {r}");
    }
    f.close_stream();
    let end = h.join().unwrap();
    assert_eq!(end.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
}

#[test]
fn reread_even_under_a_flood_of_titles() {
    let f = FakeHyprland::start("flood");
    let (tx, rx) = mpsc::channel();
    let d = f.directory.clone();
    std::thread::spawn(move || session(&d, &mut |e| tx.send(e).is_ok()));
    rx.recv_timeout(DELAY).unwrap();
    f.write("openwindow>>583d9c8a1b20,2,Alacritty,~\n");
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(600) {
        f.write("windowtitlev2>>583d9c8a1b20,compiling\n");
        std::thread::sleep(Duration::from_millis(10)); // never 40 ms of calm
    }
    assert!(f.requests().len() >= 8, "the reread must not wait for a calm that never comes");
}

#[test]
fn invalid_utf8_title_does_not_break_state() {
    let clients = fake::CLIENTS.replacen("\"title\": \"~/projets", "\"title\": \"\u{1}~/projets", 1).into_bytes();
    // An invalid UTF-8 byte in place of the marker.
    let clients: Vec<u8> = clients.into_iter().map(|o| if o == 1 { 0xff } else { o }).collect();
    assert!(std::str::from_utf8(&clients).is_err());
    let f = FakeHyprland::start_with("utf8", &clients, false);
    let (tx, rx) = mpsc::channel();
    let d = f.directory.clone();
    std::thread::spawn(move || session(&d, &mut |e| tx.send(e).is_ok()));
    assert_eq!(rx.recv_timeout(DELAY).unwrap().workspaces.len(), 3);
}

#[test]
fn hyprland_absent_error() {
    let r = session(Path::new("/nonexistent/hypr/x"), &mut |_| true);
    assert!(r.is_err());
}
