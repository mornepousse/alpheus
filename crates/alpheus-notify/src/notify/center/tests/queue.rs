//! Tests of the bubbles that show: their order, their expiries and do-not-disturb.

use crate::notify::{
    center::{
        Center,
        tests::support::{center, critical, live, note, shown, with_actions},
    },
    close_reason::CloseReason,
    effect::Effect,
    tests::support::secs,
};
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Instant;

#[test]
fn the_next_expiry_is_the_earliest_and_none_at_rest() {
    let (mut c, t0) = (center(), Instant::now());
    assert_eq!(c.next_expiry(), None, "nothing shown: no timer");
    c.notify(Incoming { expire_ms: 10_000, ..note("a", "ten") }, t0, 0);
    c.notify(Incoming { expire_ms: 3_000, ..note("b", "three") }, t0 + secs(1), 0);
    c.notify(critical("c", "sticky"), t0, 0);
    assert_eq!(c.next_expiry(), Some(t0 + secs(4)));
    assert_eq!(c.expire(t0 + secs(4)).len(), 1);
    assert_eq!(c.next_expiry(), Some(t0 + secs(10)));
    c.expire(t0 + secs(10));
    assert_eq!(c.next_expiry(), None, "a critical bubble is sticky: no timer for it");
    assert_eq!(c.bubbles().len(), 1);
}

// ---- bubbles, do-not-disturb, unread ----

#[test]
fn at_most_max_visible_bubbles_newest_first_extras_wait() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|s| c.notify(note(s, s), t0, 0)).collect();
    assert_eq!(shown(&c), [ids[4], ids[3], ids[2], ids[1]]);
    c.close(ids[3], CloseReason::Dismissed, t0);
    assert_eq!(shown(&c), [ids[4], ids[2], ids[1], ids[0]], "the waiting one shows as room frees");
    let urgent = c.notify(critical("f", "f"), t0, 0);
    let top = c.bubbles()[0];
    assert_eq!((top.entry.id, top.critical), (urgent, true));
    assert!(!c.bubbles()[1].critical);
}

/// Extras wait and show as space frees up: a bubble waiting beyond `max_visible`
/// has no expiry yet; it gets its whole timeout from the moment it shows.
#[test]
fn a_waiting_bubble_gets_its_full_timeout_once_shown() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = ["a", "b", "c", "d", "e", "f"].iter().map(|s| c.notify(note(s, s), t0, 0)).collect();
    assert_eq!(shown(&c), [ids[5], ids[4], ids[3], ids[2]], "four show, two wait");
    assert_eq!(c.next_expiry(), Some(t0 + secs(5)));
    let first: Vec<Effect> = ids[2..].iter().rev().map(|&id| Effect::Closed(id, CloseReason::Expired)).collect();
    let mut gone = c.expire(t0 + secs(5));
    gone.sort_by_key(|e| match e {
        Effect::Closed(id, _) | Effect::Invoked(id, _) => std::cmp::Reverse(*id),
    });
    assert_eq!(gone, first, "only the four shown expire");
    assert_eq!(shown(&c), [ids[1], ids[0]], "the two waiting show now");
    assert_eq!(c.next_expiry(), Some(t0 + secs(10)), "with their whole timeout from now");
    assert!(c.expire(t0 + secs(9)).is_empty());
    assert_eq!(c.expire(t0 + secs(10)).len(), 2);
    assert_eq!(c.next_expiry(), None);
}

/// A dismissal frees room too: the bubble that takes it starts its timeout then.
#[test]
fn a_bubble_shown_by_a_dismissal_starts_its_timeout_then() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|s| c.notify(note(s, s), t0, 0)).collect();
    c.close(ids[4], CloseReason::Dismissed, t0 + secs(3));
    assert_eq!(shown(&c), [ids[3], ids[2], ids[1], ids[0]]);
    assert_eq!(c.expire(t0 + secs(5)).len(), 3, "the three shown at t0");
    assert_eq!(c.next_expiry(), Some(t0 + secs(8)), "the one shown at +3 s");
    // An action run frees room the same way.
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|s| c.notify(with_actions(note(s, s), &["go"]), t0, 0)).collect();
    assert_eq!(c.invoke(ids[4], 1, "go", t0 + secs(2)).len(), 2);
    assert_eq!(c.expire(t0 + secs(5)).len(), 3);
    assert_eq!(c.next_expiry(), Some(t0 + secs(7)), "shown at +2 s");
}

/// Critical bubbles come first, newest first; then the others, newest first.
#[test]
fn critical_bubbles_show_before_the_others() {
    let (mut c, t0) = (center(), Instant::now());
    let a = c.notify(note("a", "a"), t0, 0);
    let x = c.notify(critical("x", "x"), t0, 0);
    let b = c.notify(note("b", "b"), t0, 0);
    let y = c.notify(critical("y", "y"), t0, 0);
    let d = c.notify(note("d", "d"), t0, 0);
    assert_eq!(shown(&c), [y, x, d, b], "a waits behind the two criticals");
    assert!(c.entry(a).unwrap().live);
}

/// A bubble that has shown keeps its expiry when newer ones push it back: an app sending at
/// about max_visible / timeout keeps the bubbles expiring, live stays small, and a critical one
/// still shows at once afterwards (otherwise nothing expired, live reached
/// MAX_LIVE in about 32 s and the critical got no bubble).
#[test]
fn a_steady_flow_keeps_expiring_and_a_critical_still_shows() {
    let (mut c, t0) = (center(), Instant::now());
    let mut expired = 0;
    for i in 0..40 {
        let at = t0 + secs(i);
        expired += c.expire(at).len();
        c.notify(note("chat", &format!("m{i}")), at, 0);
        c.seen();
        assert!(live(&c) <= 6, "at {i} s: {} live", live(&c));
    }
    assert!(expired >= 30, "the bubbles keep expiring during the flow: {expired}");
    let at = t0 + secs(40);
    let urgent = c.notify(critical("upower", "Battery at 3%"), at, 0);
    assert_eq!(shown(&c).first(), Some(&urgent), "the critical one shows at once");
}

/// Shown, then pushed back behind a newer one: it still expires when its timeout ends.
#[test]
fn a_bubble_pushed_back_after_it_showed_still_expires_on_time() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = ["a", "b", "c", "d"].iter().map(|s| c.notify(note(s, s), t0, 0)).collect();
    c.seen();
    let e = c.notify(note("e", "e"), t0 + secs(2), 0);
    c.seen();
    assert_eq!(shown(&c), [e, ids[3], ids[2], ids[1]], "a pushed back");
    assert_eq!(c.next_expiry(), Some(t0 + secs(5)), "a's timer still runs");
    let gone = c.expire(t0 + secs(5));
    assert_eq!(gone.len(), 4, "a, b, c and d: {gone:?}");
    assert!(gone.contains(&Effect::Closed(ids[0], CloseReason::Expired)));
    assert_eq!(shown(&c), [e]);
    assert_eq!(c.next_expiry(), Some(t0 + secs(7)));
}

#[test]
fn do_not_disturb_shows_critical_bubbles_only_and_spends_no_token() {
    let t0 = Instant::now();
    let mut c = Center::new(&NotificationsConfig::default(), true);
    assert!(c.dnd());
    let quiet = c.notify(note("Equibop", "Lina: hi"), t0, 0);
    assert!(c.bubbles().is_empty() && !c.entry(quiet).unwrap().live, "history only");
    assert_eq!(c.view(true), NotifyView { unread: 1, dnd: true, serving: true });
    assert_eq!(c.next_expiry(), None, "no bubble: no timer");
    let urgent = c.notify(critical("upower", "Battery at 3%"), t0, 0);
    assert_eq!(shown(&c), [urgent]);
    for i in 0..20 {
        c.notify(note("Equibop", &format!("m{i}")), t0, 0);
    }
    c.set_dnd(false);
    let after = c.notify(note("Equibop", "back"), t0, 0);
    assert!(c.entry(after).unwrap().live, "do-not-disturb spent no token");
    c.set_dnd(true);
    assert_eq!(shown(&c), [urgent], "back on: only the critical one shows");
}

/// The critical ones are filtered before `max_visible` is taken: four live normal bubbles newer
/// than two criticals never hide them.
#[test]
fn do_not_disturb_filters_before_it_takes_the_visible_ones() {
    let (mut c, t0) = (center(), Instant::now());
    let a = c.notify(critical("upower", "Battery at 5%"), t0, 0);
    let b = c.notify(critical("udiskie", "Disk failing"), t0, 0);
    for s in ["1", "2", "3", "4"] {
        c.notify(note(s, s), t0, 0);
    }
    assert_eq!(c.bubbles().len(), 4);
    c.set_dnd(true);
    assert_eq!(shown(&c), [b, a]);
}

#[test]
fn replacing_a_live_bubble_under_do_not_disturb_keeps_it_live_with_a_new_expiry() {
    let (mut c, t0) = (center(), Instant::now());
    let id = c.notify(note("spotify", "Song A"), t0, 0);
    c.set_dnd(true);
    let later = t0 + secs(3);
    assert_eq!(c.notify(Incoming { replaces_id: id, ..note("spotify", "Song B") }, later, 0), id);
    let e = c.entry(id).unwrap();
    assert!(e.live && e.summary == "Song B", "updated in place, still live: {e:?}");
    assert_eq!(c.next_expiry(), Some(later + secs(5)), "its expiry recomputed");
    assert!(shown(&c).is_empty(), "not shown while do-not-disturb is on");
    c.set_dnd(false);
    assert_eq!(shown(&c), [id]);
    assert_eq!(c.expire(later + secs(5)), [Effect::Closed(id, CloseReason::Expired)], "it still closes");
    let fresh = c.notify(note("other", "x"), later, 0);
    c.set_dnd(true);
    let replaced = c.notify(Incoming { replaces_id: fresh, ..note("other", "y") }, later, 0);
    assert!(c.entry(replaced).unwrap().live);
    let gone = c.notify(Incoming { replaces_id: 999, ..note("other", "z") }, later, 0);
    assert!(!c.entry(gone).unwrap().live, "no bubble to keep: history only");
}
