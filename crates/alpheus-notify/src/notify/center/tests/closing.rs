//! Tests of how a notification ends: expired, dismissed, closed, invoked or hidden.

use crate::notify::{
    center::{
        Center,
        tests::support::{center, hidden, note, with_actions},
    },
    close_reason::CloseReason,
    effect::Effect,
    tests::support::secs,
};
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::{Duration, Instant};

/// NameLost and a dead bus: every bubble goes, silently, the history stays.
#[test]
fn hide_all_drops_every_bubble_and_keeps_the_history() {
    let mut c = Center::new(&NotificationsConfig::default(), false);
    let now = Instant::now();
    for s in ["a", "b", "c", "d", "e"] {
        c.notify(hidden(s), now, 600); // five: one more than max_visible waits its turn
    }
    c.notify(Incoming { urgency: Urgency::Critical, ..hidden("sticky") }, now, 600);
    assert!(!c.bubbles().is_empty());
    c.hide_all();
    assert!(c.bubbles().is_empty(), "no bubble, not even a waiting one");
    assert_eq!(c.next_expiry(), None, "nothing left to time");
    assert_eq!(c.history().count(), 6, "the history stays for the panel");
    assert!(c.history().all(|e| !e.live));
    assert!(c.expire(now + Duration::from_secs(3600)).is_empty(), "nothing to expire, nothing to emit");
}

#[test]
fn a_late_click_on_a_replaced_bubble_does_nothing() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(with_actions(note("Equibop", "Lina: hi"), &["default"]), t0, 0);
    c.notify(Incoming { replaces_id: id, ..with_actions(note("Equibop", "Lina: hi again"), &["default"]) }, t0, 0);
    assert!(c.invoke(id, 1, "default", t0).is_empty(), "revision 1 was replaced: stale");
    assert!(c.invoke(id, 2, "nope", t0).is_empty(), "a key it never offered");
    assert_eq!(c.invoke(id, 2, "default", t0), [Effect::Invoked(id, "default".into()), Effect::Closed(id, CloseReason::Dismissed)]);
}

#[test]
fn closing_by_expiry_dismissal_or_call() {
    let (mut c, t0) = (center(), Instant::now());
    let expired = c.notify(note("a", "expires"), t0, 0);
    let dismissed = c.notify(note("a", "dismissed"), t0, 0);
    let called = c.notify(note("a", "closed by its app"), t0, 0);
    assert_eq!(c.close(dismissed, CloseReason::Dismissed, t0), [Effect::Closed(dismissed, CloseReason::Dismissed)]);
    assert_eq!(c.entry(dismissed).map(|e| (e.live, e.read)), Some((false, true)), "kept, read");
    assert_eq!(c.close(called, CloseReason::Closed, t0), [Effect::Closed(called, CloseReason::Closed)]);
    assert!(c.entry(called).is_none(), "the app's CloseNotification removes it");
    assert_eq!(c.expire(t0 + secs(5)), [Effect::Closed(expired, CloseReason::Expired)]);
    assert_eq!(c.entry(expired).map(|e| (e.live, e.read)), Some((false, false)), "expired: in the history, unread");
    assert!(c.close(expired, CloseReason::Closed, t0).is_empty(), "not live: no signal");
    assert!(c.entry(expired).is_none(), "but removed");
    assert!(c.close(424_242, CloseReason::Closed, t0).is_empty(), "unknown: nothing");
    assert_eq!(c.history().count(), 1);
}

#[test]
fn an_action_closes_its_notification_unless_resident() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(with_actions(note("Firefox", "Download finished"), &["default", "open"]), t0, 0);
    assert_eq!(c.invoke(id, 1, "open", t0), [Effect::Invoked(id, "open".into()), Effect::Closed(id, CloseReason::Dismissed)]);
    assert!(c.entry(id).is_none(), "done: out of the history too");
    let r = c.notify(Incoming { resident: true, ..with_actions(note("Rhythmbox", "Now playing"), &["next"]) }, t0, 0);
    assert_eq!(c.invoke(r, 1, "next", t0), [Effect::Invoked(r, "next".into())]);
    assert_eq!(c.entry(r).map(|e| (e.live, e.read)), Some((true, true)), "resident: stays");
    c.expire(t0 + secs(5));
    assert!(c.invoke(r, 1, "next", t0).is_empty(), "no longer live: nothing runs");
}
