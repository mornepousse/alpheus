//! What the popup's tests share: the lengths, the start instant and the timers they build.

use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::timer::{MINUTE_MS, Timer};

/// The same lengths as the model's tests: 25 minutes of work, 5 and 15 of break, 4 rounds.
pub(super) const L: Lengths = Lengths { work: 25 * MINUTE_MS, short: 5 * MINUTE_MS, long: 15 * MINUTE_MS, rounds: 4 };

/// The instant every test starts from (Unix milliseconds).
pub(super) const T0: u64 = 1_000_000_000;

/// Nothing runs.
pub(super) fn idle() -> Timer {
    Timer::Idle { done: false }
}

/// A running countdown ending at `end`.
pub(super) fn running_countdown(end: u64, total: u64) -> Timer {
    Timer::Countdown { run: Run::Running(end), total }
}

/// A running Pomodoro phase with a minute left.
pub(super) fn running_pomodoro(phase: Phase, round: u8) -> Timer {
    Timer::Pomodoro { run: Run::Running(T0 + 60_000), phase, round }
}

/// A stopwatch that started at the test's start time.
pub(super) fn stopwatch() -> Timer {
    Timer::Stopwatch { run: Run::Running(T0) }
}

/// A paused countdown: a minute left of two.
pub(super) fn paused() -> Timer {
    Timer::Countdown { run: Run::Paused(60_000), total: 120_000 }
}
