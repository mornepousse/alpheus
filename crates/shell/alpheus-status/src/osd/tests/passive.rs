//! Tests of a passive value's trigger memory.

use crate::osd::passive::Passive;
use crate::osd::tests::support::heard_baseline;
use crate::osd::tests::support::millis;
use crate::osd::watch::GRACE;
use alpheus_sources::power::profile::Profile;
use std::time::Duration;

#[test]
fn passive_first_value_is_the_baseline() {
    let (mut p, t0) = heard_baseline(false);
    assert_eq!(p.hear(Some(true), t0 + Duration::from_secs(5)), Some(true), "a change after the grace shows");
    let mut fresh: Passive<bool> = Passive::default();
    assert_eq!(fresh.hear(Some(true), t0 + Duration::from_secs(60)), None, "the first value, however late");
}

#[test]
fn passive_inside_the_grace_nothing_shows() {
    let (mut p, t0) = heard_baseline(false);
    assert_eq!(p.hear(Some(true), (t0 + GRACE).checked_sub(millis(1)).unwrap()), None, "a change just inside the grace");
    assert_eq!(p.hear(Some(true), t0 + GRACE + millis(1)), None, "that value became the last: unchanged now");
    assert_eq!(p.hear(Some(false), t0 + GRACE + millis(2)), Some(false));
}

#[test]
fn passive_at_the_grace_end_a_change_shows() {
    let (mut p, t0) = heard_baseline(Profile::Balanced);
    assert_eq!(p.hear(Some(Profile::Performance), t0 + GRACE), Some(Profile::Performance), "at exactly its end the grace is over");
}

#[test]
fn passive_the_same_value_never_shows() {
    let (mut p, t0) = heard_baseline(true);
    for n in 1..5 {
        assert_eq!(p.hear(Some(true), t0 + Duration::from_secs(n)), None);
    }
}

#[test]
fn passive_a_source_going_down_takes_a_new_baseline() {
    let (mut p, t0) = heard_baseline(false);
    let late = t0 + Duration::from_secs(5);
    assert_eq!(p.hear(None, late), None, "the source went down");
    assert_eq!(p.hear(Some(true), late + millis(10)), None, "its first value after the restart is a baseline");
    assert_eq!(p.hear(Some(false), late + millis(500)), None, "inside the new grace");
    assert_eq!(p.hear(Some(true), late + millis(1100)), Some(true));
}
