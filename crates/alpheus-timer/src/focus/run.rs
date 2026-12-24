//! `Run`, whether a timer runs or is paused, and the moment or the length kept with it.

/// Whether a timer runs or is paused, and the one number that goes with each.
///
/// While running, a countdown or a Pomodoro phase keeps the moment it ends, and a stopwatch the
/// moment it started. Keeping a moment, not a length, means time passing needs no update: the time
/// left is always "end minus now". When paused the moment is meaningless, so what is kept is a
/// length instead: the time left, or for a stopwatch the time elapsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// The end (countdown, Pomodoro) or the start (stopwatch), in Unix milliseconds.
    Running(u64),
    /// The time left, or the time elapsed (stopwatch), in milliseconds.
    Paused(u64),
}
