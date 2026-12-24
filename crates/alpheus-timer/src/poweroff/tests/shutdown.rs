//! Tests of the scheduled shutdown's model (`shutdown.rs`): the warning, the late end, the chip
//! text, the state line and the choices. No clock, no file, no daemon.

use super::support::T0;
use crate::focus::timer::MINUTE_MS;
use crate::poweroff::shutdown::{Shutdown, WARN_MS, apply, failure, warning, warning_holds};
use crate::poweroff::shutdown_choice::ShutdownChoice;
use crate::poweroff::shutdown_step::wake;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Duration;

#[test]
fn cancel_clears_it() {
    assert_eq!(apply(Some(Shutdown { end: T0 + 1, set: T0 }), ShutdownChoice::Cancel, T0), None);
    assert_eq!(apply(None, ShutdownChoice::Cancel, T0), None);
    // A duration replaces the one pending.
    let s = apply(Some(Shutdown { end: T0 + 1, set: T0 }), ShutdownChoice::After(1_800_000), T0);
    assert_eq!(s, Some(Shutdown { end: T0 + 1_800_000, set: T0 }));
}

#[test]
fn the_chip_text_is_the_time_left_and_turns_warn_in_the_last_minute() {
    let s = Shutdown { end: T0 + 80 * MINUTE_MS, set: T0 };
    assert_eq!(s.chip_text(T0), "1h20");
    assert_eq!(s.chip_text(T0 + 1), "1h20", "rounded up");
    assert!(!s.in_warning(T0));
    assert!(!s.in_warning(s.end - WARN_MS - 1));
    assert!(s.in_warning(s.end - WARN_MS));
    assert_eq!(s.chip_text(s.end - 30_000), "1m");
    // The chip changes once a minute, and at the warning.
    assert_eq!(wake(&s, T0, false), Some(T0 + MINUTE_MS)); // 1h20 reads 1h19 from a minute on
    let quiet = Shutdown { end: T0 + 80 * MINUTE_MS - 10, set: T0 };
    assert_eq!(wake(&quiet, T0, false), Some(T0 + 80 * MINUTE_MS - 10 - 79 * MINUTE_MS));
}

#[test]
fn the_state_line_round_trips_and_refuses_the_rest() {
    let s = Shutdown { end: T0 + 5, set: T0 };
    assert_eq!(s.saved(), format!("shutdown {} {T0}", T0 + 5));
    assert_eq!(Shutdown::parse_saved(&s.saved(), T0), Some(s));
    // Past ends are kept: the warning handles them.
    assert_eq!(Shutdown::parse_saved("shutdown 5 7", T0), Some(Shutdown { end: 5, set: 7 }));
    // The old one-number line reads with a scheduled-at time of 0.
    assert_eq!(Shutdown::parse_saved("shutdown 5", T0), Some(Shutdown { end: 5, set: 0 }));
    for bad in [
        "shutdown",
        "shutdown -5",
        "shutdown 1 2 3",
        "shutdown 1 x",
        "shutdown 12x",
        "shutdown  ",
        "poweroff 5",
        "shutdown 99999999999999999999999",
    ] {
        assert_eq!(Shutdown::parse_saved(bad, T0), None, "{bad}");
    }
    assert_eq!(Shutdown::parse_saved(&format!("shutdown {}", T0 + 26 * 3_600_000), T0), None, "too far ahead to be ours");
}

#[test]
fn the_warning_is_a_sticky_critical_notice_with_a_cancel_action() {
    let n = warning();
    assert_eq!(n.urgency, Urgency::Critical);
    assert_eq!(n.expire_ms, 0, "never expires by itself");
    assert_eq!(n.tag.as_deref(), Some("shutdown"));
    assert_eq!(n.actions.len(), 1);
    assert_eq!((n.actions[0].key.as_str(), n.actions[0].label.as_str()), ("default", "Cancel"));
    assert!(!n.transient);
}

/// A power off that did not happen must not vanish: the notice names the feature as its summary
/// and says what happened as its body, like the captures' failures, and stays until it is read.
#[test]
fn power_off_failure_notice_words() {
    let n = failure();
    assert_eq!((n.summary.as_str(), n.body.as_str()), ("Power off", "Power off failed"));
    assert_eq!(n.urgency, Urgency::Critical, "critical notices have no timeout");
    assert_eq!(n.expire_ms, -1);
    assert!(n.actions.is_empty(), "nothing to click: the shutdown is gone");
    // Its own tag: the next warning, which carries `shutdown`, never replaces it.
    assert_eq!(n.tag.as_deref(), Some("shutdown-failed"));
    assert_ne!(n.tag, warning().tag);
    assert!(!n.transient && !n.resident);
}

#[test]
fn a_warning_holds_only_if_the_wall_clock_did_not_outrun_the_monotonic_one() {
    let s = Shutdown { end: T0 + 600_000, set: T0 };
    let warned = Some(s.end - 60_000);
    let ms = Duration::from_millis;
    // No sleep: equal elapsed times.
    assert!(warning_holds(&s, warned, ms(60_000), s.end));
    // Not warned: nothing holds.
    assert!(!warning_holds(&s, None, ms(60_000), s.end));
    // 12 s of sleep: the wall clock ran 12 s more than the monotonic one.
    assert!(!warning_holds(&s, warned, ms(60_000), s.end + 12_000));
    assert!(!warning_holds(&s, warned, ms(48_000), s.end));
    // The slack: a second of difference is drift, not a sleep.
    assert!(warning_holds(&s, warned, ms(59_000), s.end));
    assert!(!warning_holds(&s, warned, ms(58_999), s.end));
    assert!(!warning_holds(&s, warned, ms(60_000), s.end + 3_000), "a 3 s sleep");
    // The clock went back before the warning.
    assert!(!warning_holds(&s, warned, ms(10), s.end - 61_000));
    // The end passed by more than the slack, however the clocks agree.
    assert!(!warning_holds(&s, warned, ms(66_000), s.end + 6_000));
}
