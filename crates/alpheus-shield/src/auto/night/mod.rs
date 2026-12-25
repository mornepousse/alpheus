//! The night light's schedule: when the night starts and ends, and the temperature in between.
//!
//! It gives the colour temperature at a minute
//! of the day, and the next minute it changes. Pure: the glue reads the clock and arms the timer.
//!
//! The change is gradual: from 6500 K down to the night's temperature over the 30 minutes that end
//! at dusk, and back up over the 30 minutes that start at dawn, in whole-minute steps, so a ramp
//! is at most 30 wake-ups.
//!
//! Never: use the clock or a timer here; convert sun times with another day's offset (the day the
//! clocks change would be an hour wrong); a day without sunrise or sunset that is not a constant.
//! See: docs/features/auto.md

use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_config::commands::night_light_config::NightLightConfig;
pub use alpheus_vocab::quick::night_row::NightRow;
use local_minute::LocalMinute;
use ramp::DAY_KELVIN;
use window::{DAY, RAMP_MINUTES, Window, kelvin_at, window};

pub mod local_minute;
pub mod ramp;
pub(super) mod sun;
pub mod window;

/// What the user forced by the row, until the schedule's next settled end.
#[derive(Debug, Clone, Copy)]
struct Held {
    on: bool,
    until: LocalMinute,
}

/// The night light: the schedule, and what the user forced over it. In memory only.
#[derive(Debug)]
pub struct NightLight {
    cfg: NightLightConfig,
    held: Option<Held>,
}

impl NightLight {
    pub fn new(cfg: NightLightConfig) -> NightLight {
        NightLight { cfg, held: None }
    }

    fn window(&self, now: &LocalMinute, days_later: i64) -> Window {
        let day = now.at_minute(days_later, 0);
        window(&self.cfg.place, day.date, now.offset)
    }

    /// What the schedule alone gives.
    fn scheduled(&self, now: &LocalMinute) -> u16 {
        kelvin_at(now.minute, &self.window(now, 0), self.cfg.temperature)
    }

    /// The hold that still stands at `now`.
    fn live(&self, now: &LocalMinute) -> Option<Held> {
        self.held.filter(|h| now.instant() < h.until.instant())
    }

    /// The colour temperature in force; it clears a hold whose end has passed.
    pub fn at(&mut self, now: LocalMinute) -> u16 {
        self.held = self.live(&now);
        match self.held {
            Some(h) if h.on => self.cfg.temperature,
            Some(_) => DAY_KELVIN,
            None => self.scheduled(&now),
        }
    }

    /// Forces the opposite of what is in force (`set`).
    pub fn toggle(&mut self, now: LocalMinute) {
        let want_on = self.at(now) >= DAY_KELVIN;
        self.set(now, if want_on { NightSet::On } else { NightSet::Off });
    }

    /// Forces night or day until the schedule next settles on that state: the next dusk to hold the
    /// night, the end of the next dawn to hold the day. A ramp stops at once at the chosen end. A
    /// choice equal to what the schedule gives is no hold at all, and `Auto` clears the hold.
    pub fn set(&mut self, now: LocalMinute, to: NightSet) {
        let want_on = match to {
            NightSet::Auto => {
                self.held = None;
                return;
            }
            NightSet::On => true,
            NightSet::Off => false,
        };
        if want_on == (self.scheduled(&now) < DAY_KELVIN) {
            self.held = None;
            return;
        }
        self.held = Some(Held { on: want_on, until: self.settles(&now, want_on) });
    }

    /// The first moment after `now` the schedule is settled on night (`on`, a dusk) or on day (a dawn's
    /// end); on a polar day or night, the next local midnight.
    fn settles(&self, now: &LocalMinute, on: bool) -> LocalMinute {
        for days_later in 0..=1 {
            let w = self.window(now, days_later);
            let end = if on { w.dusk } else { w.dawn.map(|d| (d + RAMP_MINUTES) % DAY) };
            if let Some(end) = end {
                let at = now.at_minute(days_later, end);
                if at.instant() > now.instant() {
                    return at;
                }
            }
        }
        // A polar day or night has no dusk or dawn to wait for: a forced state lasts until the next
        // local midnight, and the schedule is looked at again then.
        now.at_minute(1, 0)
    }

    /// What the row says.
    pub fn row(&self, now: LocalMinute, in_use: bool) -> NightRow {
        if in_use {
            return NightRow::InUse;
        }
        match self.live(&now) {
            Some(h) if h.on => NightRow::OnUntil(LocalMinute::from_instant(h.until.instant(), now.offset).minute),
            Some(h) => NightRow::OffUntil(LocalMinute::from_instant(h.until.instant(), now.offset).minute),
            None => NightRow::Auto,
        }
    }
}
