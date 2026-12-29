use crate::sessions::mango::fake::{CLIENTS, FakeMango, MONITORS};
use crate::sessions::mango::*;
use crate::state::compositor_state::CompositorState;
use std::io;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(300);
const ERROR: &str = include_str!("../../../tests/fixtures/mango-error.json");

/// The states published and, apart, the session's own result. The session reports through a
/// channel: a mutant that never ends it fails on a timeout instead of hanging the run on a
/// `join`.
fn run(f: &FakeMango) -> (mpsc::Receiver<CompositorState>, Ended) {
    run_with(f, false)
}

fn run_with(f: &FakeMango, keyboard: bool) -> (mpsc::Receiver<CompositorState>, Ended) {
    let (tx, rx) = mpsc::channel();
    let (done, result) = mpsc::channel();
    let socket = f.socket.clone();
    std::thread::spawn(move || {
        let r = session(&socket, keyboard, &mut |e| tx.send(e).is_ok());
        let _ = done.send(r);
    });
    (rx, Ended(result))
}

struct Ended(mpsc::Receiver<io::Result<()>>);

impl Ended {
    /// The session's error, within DELAY.
    fn error(&self) -> io::Error {
        self.0.recv_timeout(DELAY).expect("the session did not end").unwrap_err()
    }
}

fn line(text: &str) -> Vec<u8> {
    format!("{}\n", text.trim_end()).into_bytes()
}

/// Two connections, one request line each, then the state.
#[test]
fn two_watches_one_request_line_each_then_the_state() {
    let f = FakeMango::start("two", Some(MONITORS), Some(CLIENTS));
    let (rx, _h) = run(&f);
    let e = rx.recv_timeout(DELAY).unwrap();
    assert_eq!(e.workspaces.len(), 2);
    assert_eq!(e.toplevels.len(), 4);
    let mut requests = f.requests();
    requests.sort();
    assert_eq!(requests, ["watch all-clients\n", "watch all-monitors\n"]);
    assert_eq!(REQUESTS, ["watch all-monitors", "watch all-clients"]);
}

/// Nothing published until both first snapshots have arrived.
#[test]
fn nothing_is_published_before_both_first_snapshots() {
    let f = FakeMango::start("half", Some(MONITORS), None);
    let (rx, _h) = run(&f);
    assert!(rx.recv_timeout(QUIET).is_err(), "monitors alone: nothing yet");
    f.push("watch all-clients", &line(CLIENTS));
    assert_eq!(rx.recv_timeout(DELAY).unwrap().toplevels.len(), 4);
}

/// Mango rewrites every client's geometry on a move; nothing the
/// bar shows changed, nothing is published.
#[test]
fn a_new_snapshot_is_published_only_when_the_state_changes() {
    let f = FakeMango::start("change", Some(MONITORS), Some(CLIENTS));
    let (rx, _h) = run(&f);
    rx.recv_timeout(DELAY).unwrap();
    let moved = CLIENTS.replace("\"x\": 2563", "\"x\": 2600");
    assert_ne!(moved, CLIENTS);
    f.push("watch all-clients", &line(&moved));
    assert!(rx.recv_timeout(QUIET).is_err(), "geometry only: no publication");
    let refocused =
        CLIENTS.replace("\"is_focused\": true", "\"is_focused\": false").replacen("\"is_focused\": false", "\"is_focused\": true", 1);
    f.push("watch all-clients", &line(&refocused));
    let e = rx.recv_timeout(DELAY).unwrap();
    assert_eq!(e.toplevels.last().map(|t| t.selector.as_str()), Some("id:28"), "28 (the first client) now focused, last");
}

#[test]
fn a_snapshot_split_across_reads_and_two_in_one_read() {
    let f = FakeMango::start("split", Some(MONITORS), Some(CLIENTS));
    let (rx, _h) = run(&f);
    rx.recv_timeout(DELAY).unwrap();
    let refocused = line(&CLIENTS.replace("\"is_focused\": true", "\"is_focused\": false"));
    let (a, b) = refocused.split_at(refocused.len() / 2);
    f.push("watch all-clients", a);
    assert!(rx.recv_timeout(QUIET).is_err(), "half a line: nothing");
    let again = line(&CLIENTS.replace("\"is_focused\": true", "\"is_focused\": false").replacen(
        "\"is_focused\": false",
        "\"is_focused\": true",
        1,
    ));
    f.push("watch all-clients", &[b, again.as_slice()].concat());
    let e = rx.recv_timeout(DELAY).unwrap();
    assert_eq!(e.toplevels.last().map(|t| t.selector.as_str()), Some("id:28"), "the second line of the read wins");
    assert!(rx.recv_timeout(QUIET).is_err(), "one publication for the two lines");
}

#[test]
fn eof_on_either_watch_ends_the_session() {
    for request in ["watch all-monitors", "watch all-clients"] {
        let f = FakeMango::start("eof", Some(MONITORS), Some(CLIENTS));
        let (rx, h) = run(&f);
        rx.recv_timeout(DELAY).unwrap();
        f.close(request);
        assert_eq!(h.error().kind(), io::ErrorKind::UnexpectedEof, "{request}");
    }
}

#[test]
fn an_error_reply_ends_the_session() {
    let f = FakeMango::start("error", Some(ERROR), Some(CLIENTS));
    let (rx, h) = run(&f);
    let e = h.error();
    assert!(e.to_string().contains("mango refused"), "{e}");
    assert!(rx.try_recv().is_err(), "nothing published");
}

#[test]
fn a_line_that_is_not_json_ends_the_session() {
    let f = FakeMango::start("garbage", Some(MONITORS), Some("Failed to connect"));
    let (_rx, h) = run(&f);
    assert!(h.error().to_string().contains("unreadable mango line"));
}

/// A line of exactly 1 MiB is read; one byte more ends the session.
#[test]
fn a_line_over_1_mib_ends_the_session() {
    let f = FakeMango::start("long", Some(MONITORS), Some(CLIENTS));
    let (rx, h) = run(&f);
    rx.recv_timeout(DELAY).unwrap();
    let mut exact = b"{\"clients\":[]}".to_vec();
    exact.resize(MAX_LINE, b' ');
    exact.push(b'\n');
    f.push("watch all-clients", &exact);
    let e = rx.recv_timeout(DELAY).unwrap();
    assert!(e.toplevels.is_empty(), "the 1 MiB line was read");
    f.push("watch all-clients", &vec![b' '; MAX_LINE + 1]);
    let err = h.error();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{err}");
    assert!(err.to_string().contains("over 1 MiB"), "{err}");
}

/// The same monitors with another layout.
fn relayout() -> Vec<u8> {
    let other = MONITORS.replace("\"keyboardlayout\": \"English (US)\"", "\"keyboardlayout\": \"French (AZERTY)\"");
    assert_ne!(other, MONITORS);
    line(&other)
}

/// Without the keyboard module a layout switch changes nothing the bar shows: no publication,
/// no wake-up of the loop.
#[test]
fn a_layout_change_without_keyboard_publishes_nothing() {
    let f = FakeMango::start("layout-off", Some(MONITORS), Some(CLIENTS));
    let (rx, _h) = run_with(&f, false);
    assert_eq!(rx.recv_timeout(DELAY).unwrap().layout, None);
    f.push("watch all-monitors", &relayout());
    assert!(rx.recv_timeout(QUIET).is_err(), "layout only, module off: no publication");
}

#[test]
fn a_layout_change_with_keyboard_publishes_it() {
    let f = FakeMango::start("layout-on", Some(MONITORS), Some(CLIENTS));
    let (rx, _h) = run_with(&f, true);
    assert_eq!(rx.recv_timeout(DELAY).unwrap().layout.as_deref(), Some("English (US)"));
    f.push("watch all-monitors", &relayout());
    let e = rx.recv_timeout(DELAY).unwrap();
    assert_eq!(e.layout.as_deref(), Some("French (AZERTY)"));
    assert_eq!(e.mode.as_deref(), Some("default"));
}

#[test]
fn mango_absent_error() {
    assert!(session(Path::new("/nonexistent/mango.sock"), false, &mut |_| true).is_err());
}
