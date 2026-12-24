//! Tests of the centre's guards against a flood: the buckets, the live cap and the demotions.

use crate::notify::{
    center::{
        MAX_BUCKETS, MAX_LIVE,
        tests::support::{center, critical, live, note, shown},
    },
    close_reason::CloseReason,
    effect::Effect,
};
use alpheus_vocab::notify::urgency::Urgency;
use std::time::{Duration, Instant};

#[test]
fn ten_bubbles_then_one_per_second_and_critical_bypasses_the_bucket() {
    let (mut c, t0) = (center(), Instant::now());
    for i in 0..10 {
        c.notify(note("spammer", &format!("n{i}")), t0, 0);
    }
    assert_eq!(live(&c), 10);
    let id = c.notify(note("spammer", "n10"), t0, 0);
    assert!(!c.entry(id).unwrap().live, "the 11th: history only");
    assert_eq!(c.history().next().map(|e| e.id), Some(id), "but in the history");
    let urgent = c.notify(critical("spammer", "disk full"), t0, 0);
    assert!(c.entry(urgent).unwrap().live, "critical bypasses the bucket");
    let other = c.notify(note("Firefox", "done"), t0, 0);
    assert!(c.entry(other).unwrap().live, "one bucket per application");
    let id = c.notify(note("spammer", "n11"), t0 + Duration::from_millis(1_000), 0);
    assert!(c.entry(id).unwrap().live, "one token back after a second");
    let id = c.notify(note("spammer", "n12"), t0 + Duration::from_millis(1_500), 0);
    assert!(!c.entry(id).unwrap().live, "and only one");
}

/// An application sending 1000 notifications in a loop.
#[test]
fn an_app_sending_1000_notifications_in_a_loop_stays_bounded() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = (0..1000).map(|i| c.notify(note("spammer", &format!("n{i}")), t0, 0)).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "every one answered with its own id");
    assert_eq!(c.history().count(), 50, "the history cap");
    assert_eq!(c.history().next().map(|e| e.summary.as_str()), Some("n999"));
    assert_eq!(live(&c), 10, "the bucket: 10 bubbles");
    assert_eq!(shown(&c), [ids[9], ids[8], ids[7], ids[6]], "4 shown, newest first");
    assert!(c.slots.len() <= 50 + MAX_LIVE, "{} entries", c.slots.len());
    assert_eq!(c.buckets.len(), 1);
    assert_eq!(c.view(true).unread, 50);
    let same: Vec<u32> = (0..1000).map(|_| c.notify(note("looper", "same"), t0, 0)).collect();
    assert!(same.iter().all(|id| *id == same[0]), "identical ones merge into one");
    let mut c = center();
    for i in 0..1000 {
        c.notify(note(&format!("app{i}"), "x"), t0, 0);
    }
    assert_eq!(live(&c), MAX_LIVE, "a new name each time: still at most 32 bubbles");
    assert!(c.buckets.len() <= MAX_BUCKETS);
    assert!(c.slots.len() <= 50 + MAX_LIVE);
}

/// A flood of distinct criticals never blocks a real one: past `max_visible` × 2 live criticals,
/// the oldest goes to the history, closed as expired.
#[test]
fn a_flood_of_criticals_never_blocks_a_real_one() {
    let (mut c, t0) = (center(), Instant::now());
    let flood: Vec<u32> = (0..8).map(|i| c.notify(critical("flooder", &format!("f{i}")), t0, 0)).collect();
    assert!(c.take_effects().is_empty(), "eight live criticals: the cap, nothing demoted");
    let real = c.notify(critical("upower", "Battery at 3%"), t0, 0);
    assert_eq!(c.take_effects(), [Effect::Closed(flood[0], CloseReason::Expired)], "the oldest demoted");
    assert!(c.take_effects().is_empty(), "taken once");
    assert_eq!(c.entry(flood[0]).map(|e| e.live), Some(false), "kept in the history");
    assert_eq!(shown(&c)[0], real, "the real one on top");
    for i in 8..40 {
        c.notify(critical("flooder", &format!("f{i}")), t0, 0);
    }
    assert_eq!(c.take_effects().len(), 32, "one demoted per newcomer");
    let crit = c.slots.iter().filter(|s| s.entry.live && s.entry.urgency == Urgency::Critical).count();
    assert_eq!(crit, 8, "never more than max_visible × 2");
    let last = c.notify(critical("udiskie", "Disk failing"), t0, 0);
    assert_eq!(shown(&c)[0], last, "a real one still shows after a long flood");
}

/// The live cap never blocks a critical one: the oldest live normal bubble goes to the
/// history, closed as expired, to make room.
#[test]
fn a_critical_one_gets_a_bubble_at_the_live_cap() {
    let (mut c, t0) = (center(), Instant::now());
    let ids: Vec<u32> = (0..MAX_LIVE).map(|i| c.notify(note(&format!("app{i}"), "x"), t0, 0)).collect();
    assert_eq!(live(&c), MAX_LIVE);
    assert!(c.take_effects().is_empty());
    let urgent = c.notify(critical("upower", "Battery at 3%"), t0, 0);
    assert_eq!(shown(&c).first(), Some(&urgent), "it shows");
    assert_eq!(live(&c), MAX_LIVE, "still at the cap");
    assert_eq!(c.take_effects(), [Effect::Closed(ids[0], CloseReason::Expired)], "the oldest made room");
    assert_eq!(c.entry(ids[0]).map(|e| e.live), Some(false), "kept in the history");
    let late = c.notify(note("late", "y"), t0, 0);
    assert!(!c.entry(late).unwrap().live, "a normal one still waits for room: history only");
    // Dismissed, then sent again within the merge window, at the cap: a bubble again, never
    // merged into the closed one.
    c.close(urgent, CloseReason::Dismissed, t0);
    c.notify(note("filler", "z"), t0, 0);
    assert_eq!(live(&c), MAX_LIVE);
    let again = c.notify(critical("upower", "Battery at 3%"), t0, 0);
    assert_ne!(again, urgent, "not merged");
    assert_eq!(shown(&c).first(), Some(&again));
}
