//! The deadlines the wiring arms: how long to wait, and when the shutdown's one deadline fires.
//! It also says whether two deadlines are the same.

use crate::poweroff::shutdown::{self, Shutdown, warning_holds};
use crate::poweroff::shutdown_step::{next, wake};
use std::time::{Duration, Instant};

/// The most a deadline looks ahead, in milliseconds: the longest timer is a day, and a running
/// end read back from the file is at most 25 hours ahead. A longer wait is cut to this.
const WAIT_MAX_MS: u64 = 25 * 3_600_000;
/// Two deadlines this close are the same one: `TimerApp::sync` leaves an armed deadline alone rather
/// than re-arm it for a few milliseconds' difference, so the clock tick does not re-arm a timer
/// already set.
const SAME_DEADLINE: Duration = Duration::from_millis(5);

/// The most a held step waits for its next real look, counted from the last one: the once-a-minute
/// recheck. Every check that finds the step held (the deadline, the clock's minute tick, answered
/// from the memo) moves the deadline a minute on, so without this cap a check that lands inside
/// `HELD_MEMO` pushes the next real look to its own time plus a minute: up to 90 s after the last
/// look, and an unlock goes unseen for that long.
const HELD_RECHECK: Duration = Duration::from_millis(shutdown::WARN_MS);

/// When the shutdown's one deadline fires: the next step, the chip's minute or the warning's next
/// look at the lock (`shutdown::wake`), the server grace of a deferred warning, and, while a step is
/// held (`lock_seen`, Some only then), never later than `HELD_RECHECK` after the last real look.
/// The cap applies only while a step is due or a warning in force, the cases where a check looks at
/// the lock: with none (a wall clock stepped back) it would name an instant nothing can answer, and
/// the deadline would spin. It is never in the past: `mono` at the earliest.
pub fn shutdown_at(
    s: Option<Shutdown>,
    warned: Option<u64>,
    warned_elapsed: Duration,
    now: u64,
    mono: Instant,
    lock_seen: Option<Instant>,
    grace: Option<Instant>,
) -> Option<Instant> {
    let at = s.and_then(|s| {
        let holds = warning_holds(&s, warned, warned_elapsed, now);
        let at = wake(&s, now, holds).and_then(|t| mono.checked_add(wait_for(t, now)))?;
        let looks = holds || next(&s, now, holds).1.is_some();
        Some(match lock_seen {
            Some(seen) if looks => at.min((seen + HELD_RECHECK).max(mono)),
            _ => at,
        })
    });
    let grace = grace.filter(|_| s.is_some());
    match (at, grace) {
        (Some(a), Some(g)) => Some(a.min(g)),
        (a, g) => a.or(g),
    }
}

/// How long to wait until `target_ms`, from `now_ms` (both Unix milliseconds): zero once the
/// target is past, and never more than 25 hours.
pub fn wait_for(target_ms: u64, now_ms: u64) -> Duration {
    Duration::from_millis(target_ms.saturating_sub(now_ms).min(WAIT_MAX_MS))
}

/// Whether two instants are within `SAME_DEADLINE` of each other, in either order.
pub fn same_deadline(a: Instant, b: Instant) -> bool {
    a.saturating_duration_since(b) < SAME_DEADLINE && b.saturating_duration_since(a) < SAME_DEADLINE
}
