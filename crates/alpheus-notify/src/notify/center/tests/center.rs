//! Tests of the centre's history and of its unread count.

use crate::notify::{
    center::{
        Center,
        tests::support::{center, history, note, shown},
    },
    close_reason::CloseReason,
    effect::Effect,
    tests::support::secs,
};
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Instant;

// ---- history, transient, closing ----

#[test]
fn the_history_keeps_the_newest_and_0_keeps_none() {
    let t0 = Instant::now();
    let mut c = Center::new(&NotificationsConfig { history: 3, ..NotificationsConfig::default() }, false);
    for s in ["a", "b", "c", "d"] {
        c.notify(note("x", s), t0, 0);
    }
    assert_eq!(history(&c), ["d", "c", "b"]);
    assert_eq!(shown(&c).len(), 4, "a left the history; its bubble stays");
    c.expire(t0 + secs(5));
    assert_eq!(c.slots.len(), 3, "once expired, the evicted one is gone");
    let mut none = Center::new(&NotificationsConfig { history: 0, ..NotificationsConfig::default() }, false);
    let id = none.notify(note("x", "only a bubble"), t0, 0);
    assert_eq!(none.history().count(), 0);
    assert_eq!(shown(&none), [id], "bubbles still show");
    assert_eq!(none.view(true).unread, 0);
    none.expire(t0 + secs(5));
    assert!(none.slots.is_empty(), "nothing kept");
}

#[test]
fn a_transient_notification_is_a_bubble_only() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(Incoming { transient: true, ..note("blueman", "Connected") }, t0, 0);
    assert_eq!(shown(&c), [id]);
    assert_eq!((c.history().count(), c.view(true).unread), (0, 0));
    assert_eq!(c.expire(t0 + secs(5)), [Effect::Closed(id, CloseReason::Expired)]);
    assert!(c.entry(id).is_none(), "gone");
}

#[test]
fn unread_counts_the_history_until_the_panel_opens() {
    let (mut c, t0) = (center(), Instant::now());
    assert_eq!(c.view(false), NotifyView { unread: 0, dnd: false, serving: false });
    c.notify(note("a", "1"), t0, 0);
    c.notify(note("b", "2"), t0, 0);
    c.notify(Incoming { transient: true, ..note("c", "3") }, t0, 0);
    assert_eq!(c.view(true).unread, 2, "a transient one is never unread");
    c.mark_read();
    assert_eq!(c.view(true).unread, 0);
    let id = c.notify(note("a", "4"), t0, 0);
    assert_eq!(c.view(true).unread, 1);
    c.remove(id);
    assert_eq!((c.view(true).unread, c.history().count()), (0, 2), "removed from the history");
    assert!(shown(&c).contains(&id), "its bubble stays until it goes");
    let closed = c.clear();
    assert_eq!(closed.len(), 4, "every live bubble closed as dismissed: {closed:?}");
    assert!(closed.iter().all(|e| matches!(e, Effect::Closed(_, CloseReason::Dismissed))));
    assert_eq!((c.history().count(), c.bubbles().len(), c.next_expiry()), (0, 0, None));
}
