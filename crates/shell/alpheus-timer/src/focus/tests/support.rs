//! What the timer's tests share: the lengths, the start instant and the timers they build.

use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::timer::{MINUTE_MS, Timer};
use crate::poweroff::shutdown::Shutdown;

/// Lengths used by every test: 25 minutes of work, 5 of short break, 15 of long break, 4 rounds.
pub(super) const L: Lengths = Lengths { work: 25 * MINUTE_MS, short: 5 * MINUTE_MS, long: 15 * MINUTE_MS, rounds: 4 };

/// The instant every test starts from (Unix milliseconds); any time works, none is special.
pub(super) const T0: u64 = 1_000_000_000;

/// A countdown of `total` milliseconds that is running and ends at `end`.
pub(super) fn running_countdown(end: u64, total: u64) -> Timer {
    Timer::Countdown { run: Run::Running(end), total }
}

/// A Pomodoro phase that is running and ends at `end`.
pub(super) fn running_pomodoro(end: u64, phase: Phase, round: u8) -> Timer {
    Timer::Pomodoro { run: Run::Running(end), phase, round }
}

/// The shutdown chip's own time: ends `minutes` from `T0`.
pub(super) fn shutdown_in(minutes: u64) -> Shutdown {
    Shutdown { end: T0 + minutes * MINUTE_MS, set: T0 }
}
