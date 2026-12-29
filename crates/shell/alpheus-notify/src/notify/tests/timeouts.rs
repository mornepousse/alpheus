//! Tests of how long a bubble stays.

use crate::notify::{
    tests::support::secs,
    timeouts::{Timeouts, timeout},
};
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Duration;

// ---- timeouts (docs/decisions.md, "A bubble's timeout follows its urgency") ----

#[test]
fn a_bubbles_timeout_follows_its_urgency_and_the_apps_own_choice() {
    use Urgency::{Critical, Low, Normal};
    let t = Timeouts::of(&NotificationsConfig::default());
    assert_eq!(timeout(Normal, -1, &t), Some(secs(5)), "-1: the default");
    assert_eq!(timeout(Low, -7, &t), Some(secs(5)), "any negative: the default");
    assert_eq!(timeout(Normal, 3_000, &t), Some(secs(3)));
    assert_eq!(timeout(Normal, 2_500, &t), Some(Duration::from_millis(2_500)));
    assert_eq!(timeout(Normal, 500, &t), Some(secs(2)), "clamped up to timeout_min");
    assert_eq!(timeout(Normal, 25_000, &t), Some(secs(20)), "Chromium's 25 s, down to timeout_max");
    assert_eq!(timeout(Normal, i32::MAX, &t), Some(secs(20)));
    assert_eq!(timeout(Normal, 0, &t), Some(secs(20)), "0: timeout_max unless critical");
    for ms in [-1, 0, 3_000] {
        assert_eq!(timeout(Critical, ms, &t), None, "critical is always sticky ({ms})");
    }
    let odd = Timeouts { default: secs(5), min: secs(30), max: secs(10) };
    assert_eq!(timeout(Normal, 1_000, &odd), Some(secs(10)), "min above max: no panic");
}
