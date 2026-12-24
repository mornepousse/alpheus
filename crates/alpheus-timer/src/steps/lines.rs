//! The log lines of a change and of an end, in fixed words.

use crate::focus::change::Change;
use crate::focus::end::End;
use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::text::length_text;
use crate::focus::timer::Timer as Model;

/// The total length of a countdown, for the `added` line; None for any other timer.
fn total_of(t: &Model) -> Option<u64> {
    match t {
        Model::Countdown { total, .. } => Some(*total),
        _ => None,
    }
}

/// The log line a change makes (the words are fixed: see docs/decisions.md, "Logs carry fixed
/// words and numbers only"). None when the change was not worth a line: `Seen`, or a change with
/// nothing to act on.
// a Toggle is logged as the pause or resume it stands for.
#[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
pub fn change_line(before: &Model, after: &Model, c: Change, _l: &Lengths) -> Option<String> {
    if before == after {
        return None;
    }
    // `?` on the `total_of` calls gives None (no line) if a countdown's length is missing.
    Some(match c {
        Change::Seen => return None,
        Change::Countdown(_) => format!("timer: countdown started ({})", length_text(total_of(after)?)),
        Change::Pomodoro => "timer: pomodoro started".into(),
        Change::Stopwatch => "timer: stopwatch started".into(),
        Change::Pause => "timer: paused".into(),
        Change::Resume => "timer: resumed".into(),
        Change::Toggle if before.running() => "timer: paused".into(),
        Change::Toggle => "timer: resumed".into(),
        Change::Add(_) => {
            let added = total_of(after)?.saturating_sub(total_of(before)?);
            format!("timer: added {}", length_text(added))
        }
        Change::Skip => match after {
            Model::Pomodoro { phase: Phase::ShortBreak, .. } => "timer: skipped to short break".into(),
            Model::Pomodoro { phase: Phase::LongBreak, .. } => "timer: skipped to long break".into(),
            Model::Pomodoro { phase: Phase::Work, .. } => "timer: skipped to work".into(),
            _ => "timer: skipped to the end".into(),
        },
        Change::Stop => "timer: stopped".into(),
    })
}

/// The log line of an end, in fixed words. The stopwatch's stop at 24 hours only logs: see
/// docs/decisions.md, "The 24-hour stopwatch stop is silent".
pub fn end_line(end: End) -> &'static str {
    match end {
        End::Countdown { .. } => "timer: countdown ended",
        End::WorkDone { .. } => "timer: pomodoro work ended",
        End::BreakDone { .. } => "timer: pomodoro break ended",
        End::SetDone { .. } => "timer: pomodoro set ended",
        End::StopwatchCap => "timer: stopwatch stopped at 24 h",
    }
}
