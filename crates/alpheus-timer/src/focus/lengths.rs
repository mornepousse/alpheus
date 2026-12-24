//! `Lengths`, the Pomodoro's lengths and its rounds, as the `[timer]` section gives them.

use crate::focus::phase::Phase;
use crate::focus::timer::MINUTE_MS;
use alpheus_config::panels::timer_config::TimerConfig;

/// The Pomodoro's lengths, in milliseconds, and its rounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lengths {
    pub work: u64,
    pub short: u64,
    pub long: u64,
    /// How many work sessions come before the long break.
    pub rounds: u8,
}

impl Lengths {
    /// The lengths of the `[timer]` section, which counts them in minutes.
    pub fn of(c: &TimerConfig) -> Lengths {
        // `saturating_mul` stops at the largest number instead of wrapping round on overflow.
        let ms = |minutes: u32| u64::from(minutes).saturating_mul(MINUTE_MS);
        Lengths { work: ms(c.work), short: ms(c.short_break), long: ms(c.long_break), rounds: c.rounds }
    }

    /// How long phase `p` lasts.
    pub fn phase(&self, p: Phase) -> u64 {
        match p {
            Phase::Work => self.work,
            Phase::ShortBreak => self.short,
            Phase::LongBreak => self.long,
        }
    }
}
