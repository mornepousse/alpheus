//! Tests of the session bookkeeping: socketpairs stand for the helper.

use std::io::Write;
use std::os::unix::net::UnixStream;

use crate::helper::conversation::Conversation;
use crate::helper::event::Event;
use crate::helper::line::HelperLine;
use crate::helper::session::HelperSession;

fn session() -> (HelperSession, UnixStream) {
    let (a, b) = UnixStream::pair().unwrap();
    (HelperSession::over_socket(a, "alice", "c").unwrap(), b)
}

fn lines(e: Event) -> (Vec<HelperLine>, Option<bool>) {
    match e {
        Event::Open(l) | Event::Authenticated(l) => (l, None),
        Event::Failed { lines, restart } => (lines, Some(restart)),
        Event::Stale => panic!("stale"),
    }
}

#[test]
fn a_wrong_password_ends_the_session_and_a_restart_survives() {
    let mut c = Conversation::default();
    let (s1, mut p1) = session();
    let g1 = c.begin(s1);
    p1.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    assert!(matches!(c.read(g1), Event::Open(_)));
    c.respond(b"nope").unwrap();
    p1.write_all(b"FAILURE\n").unwrap();
    let Event::Failed { restart, .. } = c.read(g1) else { panic!("not a failure") };
    assert!(restart, "it asked a question: start again at once");
    assert!(!c.is_live(), "the failed session is gone before the restart installs another");
    // What the caller does next: a new session, which stays.
    let (s2, mut p2) = session();
    let g2 = c.begin(s2);
    assert_ne!(g1, g2);
    p2.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    assert!(c.is_live());
    let (l, _) = lines(c.read(g2));
    assert!(l == [HelperLine::EchoOff("Password: ".into())], "the new session is read");
    assert!(c.is_live(), "and kept");
}

#[test]
fn a_failure_with_nothing_asked_does_not_restart() {
    let mut c = Conversation::default();
    let (s, mut p) = session();
    let g = c.begin(s);
    p.write_all(b"PAM_ERROR_MSG Incorrect permissions\nFAILURE\n").unwrap();
    let Event::Failed { restart, lines } = c.read(g) else { panic!("not a failure") };
    assert!(!restart, "waits for Enter instead of looping");
    assert_eq!(lines.len(), 2);
    assert!(!c.is_live());
}

#[test]
fn success_releases_the_session() {
    let mut c = Conversation::default();
    let (s, mut p) = session();
    let g = c.begin(s);
    p.write_all(b"SUCCESS\n").unwrap();
    assert!(matches!(c.read(g), Event::Authenticated(_)));
    assert!(!c.is_live());
}

#[test]
fn a_stale_generation_is_ignored_and_never_read() {
    let mut c = Conversation::default();
    let (old, mut old_peer) = session();
    let g_old = c.begin(old);
    let (new, mut new_peer) = session();
    let g_new = c.begin(new);
    let _ = old_peer.write_all(b"FAILURE\n"); // its session is gone: the write may fail
    new_peer.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
    assert!(c.read(g_old) == Event::Stale, "the old source is to be removed");
    assert!(c.is_live(), "and the current session is untouched");
    assert!(matches!(c.read(g_new), Event::Open(_)));
    c.end();
    assert!(c.read(g_new) == Event::Stale, "no session: stale");
}
