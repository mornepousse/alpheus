//! The timer's chip on the bar, alone and behind a scheduled shutdown's.

use crate::focus::phase::Phase;
use crate::focus::timer::{MINUTE_MS, Timer};
use crate::poweroff::shutdown::Shutdown;
use alpheus_bar::launch::shutdown::minutes_text;
use alpheus_bar::layout::icons::POWER;
use std::fmt::Write as _;
// The rest of the chip's glyphs are the bar's (`icons.rs`).
use alpheus_bar::layout::icons::{BREAK, STOPWATCH, WORK};
use alpheus_bar::layout::segments::glyphs::PAUSE;
use alpheus_config::panels::timer_idle::TimerIdle;
use alpheus_vocab::timer::chip_look::ChipLook;
use alpheus_vocab::timer::timer_chip::{DONE, TIMER, TimerChip};

impl Timer {
    /// What the bar draws, at `now`; None when the chip is hidden.
    pub fn chip(&self, now: u64, idle: TimerIdle) -> Option<TimerChip> {
        // For a timer that runs or is paused: its own glyph, and its figure in minutes. A
        // countdown or a Pomodoro phase shows the minutes left rounded up (25:00 reads `25m` until
        // 24:00 is left), a stopwatch the minutes elapsed rounded down (`0m` for the first minute).
        let (mode_glyph, minutes) = match self {
            Self::Idle { done: true } => return Some(TimerChip { glyph: DONE, text: Some("done".into()), look: ChipLook::Done }),
            Self::Idle { done: false } => {
                return match idle {
                    TimerIdle::Glyph => Some(TimerChip { glyph: TIMER, text: None, look: ChipLook::Idle }),
                    TimerIdle::Hidden => None,
                };
            }
            Self::Countdown { .. } => (TIMER, self.left(now)?.div_ceil(MINUTE_MS)),
            Self::Pomodoro { phase, .. } => {
                let glyph = if *phase == Phase::Work { WORK } else { BREAK };
                (glyph, self.left(now)?.div_ceil(MINUTE_MS))
            }
            Self::Stopwatch { .. } => (STOPWATCH, self.elapsed(now)? / MINUTE_MS),
        };
        // A paused timer shows the pause glyph in place of its own.
        let paused = self.paused_now();
        let glyph = if paused { PAUSE } else { mode_glyph };
        let look = if paused { ChipLook::Paused } else { ChipLook::Running };
        Some(TimerChip { glyph, text: Some(minutes_text(minutes)), look })
    }
}

/// The chip with a scheduled shutdown in front of the timer's: the power glyph and the time left,
/// then ` · ` and the timer's own glyph and text when it has any (`⏻ 1h20 · 󰔛 25m`). The chip turns
/// to the warn look in the shutdown's last minute. With no shutdown it is `timer` as it was. Shown
/// even when the timer's idle chip is hidden: a pending shutdown must be seen.
pub fn chip_with_shutdown(timer: Option<TimerChip>, s: Option<&Shutdown>, now: u64) -> Option<TimerChip> {
    let Some(s) = s else { return timer };
    let mut text = s.chip_text(now);
    if let Some(TimerChip { glyph, text: Some(t), .. }) = &timer {
        let _ = write!(text, " \u{b7} {glyph} {t}");
    }
    let look = if s.in_warning(now) { ChipLook::Warn } else { ChipLook::Running };
    Some(TimerChip { glyph: POWER, text: Some(text), look })
}
