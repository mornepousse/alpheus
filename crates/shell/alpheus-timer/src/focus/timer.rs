//! The focus timer's model: a countdown, a Pomodoro or a stopwatch, and everything it shows.
//!
//! Never:
//! - read a clock: the caller always passes `now`, so a test can pick any time it likes;
//! - read or write a file, or start anything (a thread, a process, a timer).
//!
//! See: docs/features/timer.md, and
//! docs/decisions.md ("The timer counts wall-clock time", "A late end is applied once").

use crate::focus::change::Change;
use crate::focus::end::End;
use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::run::Run;

/// One second, in milliseconds. Every time and length in this file is in milliseconds.
pub const SECOND_MS: u64 = 1_000;
pub const MINUTE_MS: u64 = 60_000;
/// The longest countdown, and the stopwatch's cap: one day.
pub const MAX_MS: u64 = 86_400_000;

/// The timer's whole state. Only one timer exists at a time.
///
/// A `Timer` is a small plain value (`Copy`): a change never edits it in place, `apply` returns the
/// new timer and the caller keeps that one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    /// Nothing runs. `done` is true from the end of a countdown or of a Pomodoro set until someone
    /// has looked at it: the chip then reads `done`.
    Idle {
        done: bool,
    },
    Countdown {
        run: Run,
        /// The length the countdown has in all (what `Add` lengthens).
        total: u64,
    },
    Pomodoro {
        run: Run,
        phase: Phase,
        /// The work round this phase belongs to, counted from 1.
        round: u8,
    },
    Stopwatch {
        run: Run,
    },
}

/// The phase after `phase` of `round`, and the round it belongs to. A work phase on the last round
/// goes to the long break, which closes the set. None after the long break: the set is over.
fn next_phase(phase: Phase, round: u8, rounds: u8) -> Option<(Phase, u8)> {
    match phase {
        Phase::Work if round >= rounds => Some((Phase::LongBreak, round)),
        Phase::Work => Some((Phase::ShortBreak, round)),
        Phase::ShortBreak => Some((Phase::Work, round.saturating_add(1))),
        Phase::LongBreak => None,
    }
}

/// The next instant a countdown's shown figure changes.
///
/// A countdown shows its time left rounded up to a whole `step` (a minute on the chip, a second in
/// the popup). That figure drops when the time left falls to one step fewer. Example: with `step`
/// one minute and 25 minutes left, the chip reads `25m`; it reads `24m` from the moment 24 minutes
/// are left, which is `end - 24 min`, and that is what this returns.
pub(crate) fn countdown_tick(end: u64, now: u64, step: u64) -> u64 {
    let left = end.saturating_sub(now);
    let steps_shown = left.div_ceil(step);
    let left_at_next_figure = steps_shown.saturating_sub(1).saturating_mul(step);
    end.saturating_sub(left_at_next_figure)
}

impl Timer {
    /// The timer after change `c`, at `now`. A change that has nothing to act on (a pause when
    /// idle, a skip outside a Pomodoro, an add outside a countdown) returns the timer unchanged.
    // a Toggle is the pause or resume it stands for.
    #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
    pub fn apply(self, c: Change, l: &Lengths, now: u64) -> Self {
        match c {
            // Starting a timer replaces whatever ran, and asks nothing first.
            Change::Countdown(ms) => {
                let total = ms.clamp(SECOND_MS, MAX_MS);
                Self::Countdown { run: Run::Running(now.saturating_add(total)), total }
            }
            Change::Pomodoro => Self::Pomodoro { run: Run::Running(now.saturating_add(l.work)), phase: Phase::Work, round: 1 },
            Change::Stopwatch => Self::Stopwatch { run: Run::Running(now) },
            Change::Pause => self.paused(now),
            Change::Resume => self.resumed(now),
            Change::Toggle if self.running() => self.paused(now),
            Change::Toggle => self.resumed(now),
            Change::Add(ms) => match self {
                Self::Countdown { run, total } => {
                    // The total never goes past a day: only the room left is added.
                    let add = ms.min(MAX_MS.saturating_sub(total));
                    let run = match run {
                        Run::Running(end) => Run::Running(end.saturating_add(add)),
                        Run::Paused(left) => Run::Paused(left.saturating_add(add)),
                    };
                    Self::Countdown { run, total: total.saturating_add(add) }
                }
                // Any other timer has nothing to lengthen: it comes back unchanged.
                other => other,
            },
            Change::Skip => match self {
                Self::Pomodoro { phase, round, .. } => match next_phase(phase, round, l.rounds) {
                    // The next phase starts now, running, even if the one skipped was paused.
                    Some((phase, round)) => Self::Pomodoro { run: Run::Running(now.saturating_add(l.phase(phase))), phase, round },
                    // Skipping the long break ends the set, with no `done` (a skip is silent).
                    None => Self::Idle { done: false },
                },
                other => other,
            },
            Change::Stop => Self::Idle { done: false },
            Change::Seen => match self {
                Self::Idle { done: true } => Self::Idle { done: false },
                other => other,
            },
        }
    }

    /// The timer paused at `now`: a running end (a moment) becomes the time left (a length).
    fn paused(self, now: u64) -> Self {
        match self {
            // The time left is cut to the total: a wall clock set backwards would otherwise make
            // it look longer than the countdown itself.
            Self::Countdown { run: Run::Running(end), total } => {
                Self::Countdown { run: Run::Paused(end.saturating_sub(now).min(total)), total }
            }
            Self::Pomodoro { run: Run::Running(end), phase, round } => {
                Self::Pomodoro { run: Run::Paused(end.saturating_sub(now).min(MAX_MS)), phase, round }
            }
            Self::Stopwatch { run: Run::Running(start) } => Self::Stopwatch { run: Run::Paused(now.saturating_sub(start).min(MAX_MS)) },
            // Already paused, or idle: nothing to pause.
            other => other,
        }
    }

    /// The timer resumed at `now`: the time left (a length) becomes a running end (a moment) again.
    fn resumed(self, now: u64) -> Self {
        match self {
            Self::Countdown { run: Run::Paused(left), total } => Self::Countdown { run: Run::Running(now.saturating_add(left)), total },
            Self::Pomodoro { run: Run::Paused(left), phase, round } => {
                Self::Pomodoro { run: Run::Running(now.saturating_add(left)), phase, round }
            }
            // A stopwatch resumes as if it had started `elapsed` ago, so it carries on from there.
            Self::Stopwatch { run: Run::Paused(elapsed) } => Self::Stopwatch { run: Run::Running(now.saturating_sub(elapsed)) },
            // Already running, or idle: nothing to resume.
            other => other,
        }
    }

    /// The timer once its end has passed at `now`, and what ended; unchanged when it has not.
    ///
    /// A late end (a laptop that slept through it) is applied once, and the next Pomodoro phase
    /// starts at `now`, not at the old end: otherwise a long sleep would make several phases end
    /// one after the other.
    pub fn due(self, l: &Lengths, now: u64) -> (Self, Option<End>) {
        match self {
            Self::Countdown { run: Run::Running(end), total } if now >= end => (Self::Idle { done: true }, Some(End::Countdown { total })),
            Self::Pomodoro { run: Run::Running(end), phase, round } if now >= end => match next_phase(phase, round, l.rounds) {
                Some((next, round)) => {
                    let t = Self::Pomodoro { run: Run::Running(now.saturating_add(l.phase(next))), phase: next, round };
                    let end = if phase == Phase::Work { End::WorkDone { next } } else { End::BreakDone { round } };
                    (t, Some(end))
                }
                // The long break ended: the set is over.
                None => (Self::Idle { done: true }, Some(End::SetDone { rounds: round })),
            },
            // The stopwatch stops itself, paused, a day after it started.
            Self::Stopwatch { run: Run::Running(start) } if now >= start.saturating_add(MAX_MS) => {
                (Self::Stopwatch { run: Run::Paused(MAX_MS) }, Some(End::StopwatchCap))
            }
            // A paused timer never ends, and nothing else has an end to pass.
            other => (other, None),
        }
    }

    /// The time left of a countdown (never above its total) or a Pomodoro phase (never above a
    /// day). None for the other timers.
    pub fn left(&self, now: u64) -> Option<u64> {
        let (run, cap) = match self {
            Self::Countdown { run, total } => (run, *total),
            Self::Pomodoro { run, .. } => (run, MAX_MS),
            _ => return None,
        };
        let left = match *run {
            Run::Running(end) => end.saturating_sub(now),
            Run::Paused(left) => left,
        };
        // The cap guards against a wall clock set backwards, which would make the time left grow.
        Some(left.min(cap))
    }

    /// The time a stopwatch has counted, at most a day. None for the other timers.
    pub fn elapsed(&self, now: u64) -> Option<u64> {
        match self {
            Self::Stopwatch { run: Run::Running(start) } => Some(now.saturating_sub(*start).min(MAX_MS)),
            Self::Stopwatch { run: Run::Paused(e) } => Some((*e).min(MAX_MS)),
            _ => None,
        }
    }

    pub fn running(&self) -> bool {
        matches!(
            self,
            Self::Countdown { run: Run::Running(_), .. }
                | Self::Pomodoro { run: Run::Running(_), .. }
                | Self::Stopwatch { run: Run::Running(_) }
        )
    }

    /// Whether the timer is paused. An idle timer is not paused: it is not started.
    pub fn paused_now(&self) -> bool {
        matches!(
            self,
            Self::Countdown { run: Run::Paused(_), .. }
                | Self::Pomodoro { run: Run::Paused(_), .. }
                | Self::Stopwatch { run: Run::Paused(_) }
        )
    }

    /// The kind of timer as a word, for log lines.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Idle { .. } => "idle",
            Self::Countdown { .. } => "countdown",
            Self::Pomodoro { .. } => "pomodoro",
            Self::Stopwatch { .. } => "stopwatch",
        }
    }

    /// The next instant the wiring must look at the timer: the end, the next change of the chip's
    /// text (the minute) or, with `each_second`, of the popup's seconds. `Some(now)` when the end
    /// has passed; None when nothing runs.
    ///
    /// This is what lets the timer sleep: the wiring arms one deadline at this instant and does
    /// nothing in between.
    pub fn next_change(&self, now: u64, each_second: bool) -> Option<u64> {
        let step = if each_second { SECOND_MS } else { MINUTE_MS };
        match self {
            Self::Countdown { run: Run::Running(end), .. } | Self::Pomodoro { run: Run::Running(end), .. } => {
                Some(if now >= *end { now } else { countdown_tick(*end, now, step) })
            }
            Self::Stopwatch { run: Run::Running(start) } => {
                let cap = start.saturating_add(MAX_MS);
                if now >= cap {
                    return Some(now);
                }
                // A stopwatch's figure is rounded down: it changes at each whole step after the
                // start. The cap is an event of its own, so the answer never goes past it.
                let elapsed = now.saturating_sub(*start);
                let next = start.saturating_add((elapsed / step).saturating_add(1).saturating_mul(step));
                Some(next.min(cap))
            }
            // Idle and paused timers change nothing by themselves: no deadline.
            _ => None,
        }
    }
}
