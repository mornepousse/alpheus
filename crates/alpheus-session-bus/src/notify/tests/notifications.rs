use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::notify::notifications::*;
use crate::wire::Message;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::messages::testing::FakeOutbox;
use crate::wire::names::NOTIFICATIONS_INTERFACE;
use crate::wire::names::NOTIFICATIONS_NAME;
use crate::wire::names::NOTIFICATIONS_PATH;
use crate::wire::names::WATCHER_NAME;
use alpheus_sources::session::centre::Centre;
use alpheus_sources::session::wire::Wire;
use alpheus_vocab::vocab::{Incoming, NotifyView};
use std::time::Instant;

/// A centre that decides nothing: these tests are about the name, the path and the replies. What
/// the server does with a real centre is tested with it (`features/notify/server/tests.rs`).
struct Mute;

impl Centre for Mute {
    type Effect = Wire;

    fn notify(&mut self, _: Incoming, _: Instant, _: u32) -> (u32, Vec<Wire>) {
        (1, Vec::new())
    }

    fn close(&mut self, _: u32, _: Instant) -> Vec<Wire> {
        Vec::new()
    }

    fn hide_all(&mut self) {}

    fn view(&self, serving: bool) -> NotifyView {
        NotifyView { unread: 0, dnd: false, serving }
    }

    fn seen(&mut self) {}

    fn bubbles(&self) -> Vec<(u32, u32, bool)> {
        Vec::new()
    }

    fn next_expiry(&self) -> Option<Instant> {
        None
    }
}

/// A call to the Notifications object as the bus delivers it (a serial, a sender).
fn call(member: &str) -> Message {
    let mut m = Message::new_method_call(NOTIFICATIONS_NAME, NOTIFICATIONS_PATH, NOTIFICATIONS_INTERFACE, member).unwrap();
    m.set_serial(7);
    m.set_sender(Some(":1.42".into()));
    m
}

fn started(_dnd: bool) -> (FakeOutbox, Notifications<Mute>) {
    let mut out = FakeOutbox::default();
    let n = Notifications::start(&mut out, Mute);
    (out, n)
}

fn held() -> Notifications<Mute> {
    let (out, mut n) = started(false);
    n.answer(out.calls[0].0, Ok(Reply::RequestName(1)));
    n
}

#[test]
fn it_asks_for_the_name_once_and_owns_that_answer_only() {
    let (out, n) = started(false);
    assert_eq!(out.calls.iter().map(|(_, c)| c.clone()).collect::<Vec<_>>(), [Call::RequestNotifications]);
    assert!(out.sent.is_empty(), "no rule: NameAcquired and NameLost are unicast, they need none");
    let id = out.calls[0].0;
    assert!(n.owns(id));
    assert!(!n.owns(CallId(id.0 + 1)));
    assert!(!n.held(), "nothing served before the bus says so");
}

#[test]
fn primary_or_already_owner_holds_queued_does_not() {
    for (code, holds) in [(1, true), (4, true), (2, false)] {
        let (out, mut n) = started(false);
        n.answer(out.calls[0].0, Ok(Reply::RequestName(code)));
        assert_eq!(n.held(), holds, "RequestName → {code}");
        assert!(!n.owns(out.calls[0].0), "answered once");
    }
    let (out, mut n) = started(false);
    n.answer(out.calls[0].0, Err(CallError::Timeout));
    assert!(!n.held(), "a lost answer: NameAcquired still decides");
    assert!(n.signal(&Signal::NameAcquired(NOTIFICATIONS_NAME.into())));
    assert!(n.held());
}

#[test]
fn only_our_names_signals_count() {
    let (_, mut n) = started(false);
    assert!(!n.signal(&Signal::NameAcquired(WATCHER_NAME.into())), "the watcher's name is the tray's business");
    assert!(!n.held());
    assert!(n.signal(&Signal::NameAcquired(NOTIFICATIONS_NAME.into())));
    assert!(n.held());
    assert!(!n.signal(&Signal::NameLost(WATCHER_NAME.into())));
    assert!(n.held(), "another name lost: still ours");
    assert!(!n.signal(&Signal::Other));
}

/// While the name is held too, a call that wants no reply gets none (a no-reply Notify is still
/// ingested: `replies_always_arrive_even_when_no_bubble_is_shown`, on a private bus).
#[test]
fn a_held_server_answers_nothing_when_no_reply_is_wanted() {
    let mut n = held();
    let mut caps = call("GetCapabilities");
    assert!(n.handle(&caps, Instant::now(), || 600).is_some(), "the control case");
    caps.set_no_reply(true);
    assert!(n.handle(&caps, Instant::now(), || 600).is_none(), "no reply wanted: none sent");
}

#[test]
fn only_the_notifications_path_is_ours() {
    assert!(serves(&call("Notify")));
    let watcher =
        Message::new_method_call(":1.1", crate::wire::names::WATCHER_PATH, crate::wire::names::WATCHER_INTERFACE, "Bogus").unwrap();
    assert!(!serves(&watcher));
    let below = Message::new_method_call(":1.1", "/org/freedesktop/Notifications/x", NOTIFICATIONS_INTERFACE, "Notify").unwrap();
    assert!(!serves(&below), "only the object itself");
}

#[test]
fn the_minute_counts_the_days_since_1970() {
    let day = minute_now() / alpheus_base::clock::DAY_MINUTES;
    assert!(i64::from(day) >= alpheus_base::clock::days_from_civil(2026, 1, 1), "day {day}: the date, not only the time of day");
}
