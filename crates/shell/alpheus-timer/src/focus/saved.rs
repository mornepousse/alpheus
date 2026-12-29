//! The state file's lines: the timer written, and read back as hostile input, alone and with the shutdown.

use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::timer::{MAX_MS, SECOND_MS, Timer};
use crate::poweroff::shutdown::Shutdown;

/// A running end read back from the state file is not believed when it is further than this from
/// now: at most 25 hours ahead, the longest timer (one day) plus an hour.
pub(crate) const SAVED_AHEAD_MS: u64 = 25 * 3_600_000;
/// The most Pomodoro rounds (`[timer] rounds`); a saved round above it is refused.
const ROUNDS_MAX: u8 = 12;

impl Timer {
    /// The state file's line (docs/features/timer.md); None while idle: nothing is kept, and
    /// `done` is not kept either.
    pub fn saved(&self) -> Option<String> {
        // Each arm writes the kind of timer, `running` or `paused`, then the numbers `parse_saved`
        // reads back in the same order. `{end}` puts the variable's value into the text.
        let line = match self {
            Self::Idle { .. } => return None,
            Self::Countdown { run: Run::Running(end), total } => format!("countdown running {end} {total}"),
            Self::Countdown { run: Run::Paused(left), total } => format!("countdown paused {left} {total}"),
            Self::Pomodoro { run: Run::Running(end), phase, round } => {
                format!("pomodoro running {end} {} {round}", phase.word())
            }
            Self::Pomodoro { run: Run::Paused(left), phase, round } => {
                format!("pomodoro paused {left} {} {round}", phase.word())
            }
            Self::Stopwatch { run: Run::Running(start) } => format!("stopwatch running {start}"),
            Self::Stopwatch { run: Run::Paused(elapsed) } => format!("stopwatch paused {elapsed}"),
        };
        Some(line)
    }

    /// A state file's text read back, treated as hostile (docs/decisions.md, "The state file is
    /// hostile input"): the file may be stale, edited by hand or not ours at all. Exact fields,
    /// digits only, and every bound: lengths from one second to a day, a running end
    /// at most 25 hours ahead, a stopwatch started ahead of now clamped to now, rounds 1 to 12.
    /// None for anything else.
    pub fn parse_saved(text: &str, now: u64) -> Option<Self> {
        // The text split on spaces. Each pattern below matches a list of exactly that many fields,
        // the first ones being fixed words; anything of another shape reaches the last arm, `_`.
        // `?` after a call that gives None ends the function with None: the text is refused.
        let fields: Vec<&str> = text.split_whitespace().collect();
        match fields.as_slice() {
            ["countdown", state, end_or_left, total] => {
                let (end_or_left, total) = (num(end_or_left)?, num(total)?);
                if !(SECOND_MS..=MAX_MS).contains(&total) {
                    return None;
                }
                let run = match *state {
                    "running" => Run::Running(believable_end(end_or_left, now)?),
                    "paused" if end_or_left <= total => Run::Paused(end_or_left),
                    _ => return None,
                };
                Some(Self::Countdown { run, total })
            }
            ["pomodoro", state, end_or_left, phase, round] => {
                let (end_or_left, phase, round) = (num(end_or_left)?, Phase::of_word(phase)?, num(round)?);
                let Ok(round) = u8::try_from(round) else { return None };
                if !(1..=ROUNDS_MAX).contains(&round) {
                    return None;
                }
                let run = match *state {
                    "running" => Run::Running(believable_end(end_or_left, now)?),
                    "paused" if end_or_left <= MAX_MS => Run::Paused(end_or_left),
                    _ => return None,
                };
                Some(Self::Pomodoro { run, phase, round })
            }
            ["stopwatch", "running", start] => {
                let start = num(start)?;
                // A start ahead of now (the clock was set back) is clamped to now, not refused.
                Some(Self::Stopwatch { run: Run::Running(start.min(now)) })
            }
            ["stopwatch", "paused", elapsed] => {
                let elapsed = num(elapsed)?;
                if elapsed > MAX_MS {
                    return None;
                }
                Some(Self::Stopwatch { run: Run::Paused(elapsed) })
            }
            _ => None,
        }
    }

    /// A state file's text read back into the timer (idle when there is no timer line) and the
    /// shutdown. Hostile input: at most one line of each kind, in any order, each as strict as its own
    /// parser; anything else refuses the whole text (None).
    pub fn parse_pair(text: &str, now: u64) -> Option<(Self, Option<Shutdown>)> {
        let (mut timer, mut shutdown) = (None, None);
        let mut lines = 0;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            lines += 1;
            if lines > 2 {
                return None;
            }
            if line.trim_start().starts_with("shutdown") {
                if shutdown.replace(Shutdown::parse_saved(line, now)?).is_some() {
                    return None;
                }
            } else if timer.replace(Self::parse_saved(line, now)?).is_some() {
                return None;
            }
        }
        if lines == 0 {
            return None;
        }
        Some((timer.unwrap_or(Self::Idle { done: false }), shutdown))
    }
}

/// The state file's text for the timer and the shutdown: the timer's line, then the shutdown's,
/// each on its own line; None when neither has anything to keep.
pub fn saved_pair(t: &Timer, s: Option<&Shutdown>) -> Option<String> {
    let lines: Vec<String> = t.saved().into_iter().chain(s.map(Shutdown::saved)).collect();
    if lines.is_empty() { None } else { Some(lines.join("\n")) }
}

/// A running end read from the state file, if it is believable: at most `SAVED_AHEAD_MS` after
/// `now`. An end in the past is fine (the end passed while the daemon was off, and is applied once
/// at start); one far in the future cannot be ours.
fn believable_end(end: u64, now: u64) -> Option<u64> {
    if end <= now.saturating_add(SAVED_AHEAD_MS) { Some(end) } else { None }
}

/// Plain decimal digits only (no sign, no space), as many as a u64 holds.
pub(crate) fn num(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}
