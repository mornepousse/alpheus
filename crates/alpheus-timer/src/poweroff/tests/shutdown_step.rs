//! Tests of the shutdown's steps (`shutdown_step.rs`): the warning, the late end and the looks at the lock.

use super::support::T0;
use crate::focus::timer::MINUTE_MS;
use crate::poweroff::shutdown::{Shutdown, WARN_MS};
use crate::poweroff::shutdown_step::{LOCK_SAMPLE_MS, ShutdownStep, next, wake};

#[test]
fn the_warning_comes_sixty_seconds_before_the_end() {
    let s = Shutdown { end: T0 + 3_600_000, set: T0 };
    // Far from the end: nothing due, the next step is the warning.
    assert_eq!(next(&s, T0, false), (Some(T0 + 3_600_000 - WARN_MS), None));
    assert_eq!(next(&s, T0 + 3_600_000 - WARN_MS - 1, false), (Some(T0 + 3_600_000 - WARN_MS), None));
    // At T-60 s the warning is due, and it is given now.
    let at = T0 + 3_600_000 - WARN_MS;
    assert_eq!(next(&s, at, false).1, Some(ShutdownStep::Warn { at }));
    // Warned: the next step is the end, then the power off.
    assert_eq!(next(&s, at, true), (Some(s.end), None));
    assert_eq!(next(&s, s.end - 1, true), (Some(s.end), None));
    assert_eq!(next(&s, s.end, true), (None, Some(ShutdownStep::PowerOff)));
}

#[test]
fn a_past_shutdown_warns_first_then_powers_off() {
    // The laptop woke up an hour after the end: the warning first, never the power off.
    let s = Shutdown { end: T0, set: T0 };
    let now = T0 + 3_600_000;
    let (_, due) = next(&s, now, false);
    assert_eq!(due, Some(ShutdownStep::Warn { at: now }), "a warning, not a power off");
    // Once warned, the end is a minute from now.
    let warned = s.warned_at(now);
    assert_eq!(warned.end, now + WARN_MS);
    assert_eq!(next(&warned, now, true), (Some(now + WARN_MS), None), "nothing at once");
    assert_eq!(next(&warned, now + WARN_MS, true).1, Some(ShutdownStep::PowerOff));
    // An end that is still ahead is kept when the warning is late by less than its minute.
    let ahead = Shutdown { end: now + 30_000, set: T0 };
    assert_eq!(ahead.warned_at(now).end, now + WARN_MS, "never less than a minute after the warning");
    let far = Shutdown { end: now + 90_000, set: T0 };
    assert_eq!(far.warned_at(now).end, far.end, "an end past the minute is kept");
}

/// While the warning's minute runs the lock is looked at every few seconds; at rest, and before the
/// warning, the wake is what it was.
#[test]
fn the_lock_is_sampled_only_while_the_warning_minute_runs() {
    let s = Shutdown { end: T0 + 80 * MINUTE_MS, set: T0 };
    assert_eq!(wake(&s, T0, false), Some(T0 + MINUTE_MS), "far from the end: only the chip's minute");
    let warned_at = s.end - 60_000;
    let w = Shutdown { end: warned_at + WARN_MS, set: T0 };
    assert_eq!(wake(&w, warned_at, true), Some(warned_at + LOCK_SAMPLE_MS));
    assert_eq!(wake(&w, warned_at + 57_000, true), Some(w.end), "the end comes before the next look");
    assert_eq!(wake(&w, w.end, true), None, "nothing left once the power off is due");
    assert_eq!(LOCK_SAMPLE_MS * 12, WARN_MS, "twelve looks a minute at most");
}
