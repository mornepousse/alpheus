//! `Change`, what the user, a verb or the popup asks of the timer.

/// What the user, a verb or the popup asks of the timer. (A verb is a word sent with
/// `alpheus-launch --timer`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Start a countdown of this many milliseconds (clamped to between one second and a day).
    Countdown(u64),
    Pomodoro,
    Stopwatch,
    Pause,
    Resume,
    /// Pause what runs, resume what is paused.
    Toggle,
    /// Lengthen a countdown by this many milliseconds, up to a day in all.
    Add(u64),
    /// A Pomodoro's next phase now.
    Skip,
    Stop,
    /// The end was seen: `done` clears.
    Seen,
}
