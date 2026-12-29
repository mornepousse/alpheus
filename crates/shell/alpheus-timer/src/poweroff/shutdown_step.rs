//! `ShutdownStep`, what is due of a scheduled shutdown, and the next moment the wiring looks at it.

use crate::focus::timer::{MINUTE_MS, countdown_tick};
use crate::poweroff::shutdown::{Shutdown, WARN_MS};

/// How often the lock is looked at while the warning's minute runs: a lock that starts and ends
/// inside the minute would otherwise go unseen, and the user would be powered off with a few
/// seconds of warning at the end of it. Twelve looks a minute, only during that minute.
pub const LOCK_SAMPLE_MS: u64 = 5_000;

/// What is due: the warning (given at `at`), or the power off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownStep {
    Warn { at: u64 },
    PowerOff,
}

/// The next moment the shutdown has a step, and the step due now.
///
/// Not warned: the warning is due from a minute before the end, and it is due at once, even when
/// the end is long past (the caller then moves the end with `warned_at`). Warned: the power off is
/// due from the end. Never a power off before the warning.
pub fn next(s: &Shutdown, now: u64, warned: bool) -> (Option<u64>, Option<ShutdownStep>) {
    if warned {
        if now >= s.end {
            return (None, Some(ShutdownStep::PowerOff));
        }
        return (Some(s.end), None);
    }
    let warn_at = s.end.saturating_sub(WARN_MS);
    if now >= warn_at {
        // The warning is due now. What comes after it is the end `warned_at` gives.
        return (Some(s.warned_at(now).end), Some(ShutdownStep::Warn { at: now }));
    }
    (Some(warn_at), None)
}

/// The next instant the wiring must look at the shutdown: a step, the chip's next minute, and, while
/// the warning's minute runs, the next look at the lock. None once the power off is due (nothing
/// left to wait for).
pub fn wake(s: &Shutdown, now: u64, warned: bool) -> Option<u64> {
    let (step, _) = next(s, now, warned);
    // The chip's text changes when the time left falls to one minute fewer. Past the end there is
    // nothing to show, and the step alone decides.
    let tick = (now < s.end).then(|| countdown_tick(s.end, now, MINUTE_MS));
    let sample = (warned && now < s.end).then(|| now.saturating_add(LOCK_SAMPLE_MS));
    [step, tick, sample].into_iter().flatten().min()
}
