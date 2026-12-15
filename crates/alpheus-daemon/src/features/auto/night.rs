//! The night light's schedule: when the night starts and ends, the colour temperature at a minute
//! of the day, and the next minute it changes. Pure: the glue reads the clock and arms the timer.
//!
//! The change is gradual: from 6500 K down to the night's temperature over the 30 minutes that end
//! at dusk, and back up over the 30 minutes that start at dawn, in whole-minute steps, so a ramp
//! is at most 30 wake-ups.
//!
//! Never: use the clock or a timer here; convert sun times with another day's offset (the day the
//! clocks change would be an hour wrong); a day without sunrise or sunset that is not a constant.
//! See: docs/features/auto.md

mod ramp;
mod sun;

use super::{NightLightConfig, Place};
use crate::clock::{civil_from_days, days_from_civil};
pub use ramp::{DAY_KELVIN, fill_ramp, ramp_entry, whitepoint};
use std::fmt;
use sun::Sun;

/// How long a ramp lasts, in minutes.
const RAMP_MINUTES: u16 = 30;
const DAY: u16 = 1440;

/// When the night starts and ends on one date, in minutes of the local day. A night with no dawn
/// never ends that day (`Window::night`); neither bound at all is a day that never ends
/// (`Window::day`, the midnight sun).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub dusk: Option<u16>,
    pub dawn: Option<u16>,
}

impl Window {
    /// The sun never rises: night all day.
    pub fn night() -> Window {
        Window { dusk: Some(0), dawn: None }
    }

    /// The sun never sets: day all day.
    pub fn day() -> Window {
        Window { dusk: None, dawn: None }
    }
}

/// The window of `date` (year, month, day), the sun times converted with the offset of that date's
/// clock in minutes east of UTC.
pub fn window(place: &Place, date: (i32, u8, u8), offset_minutes: i32) -> Window {
    match *place {
        Place::Hours { from, to } => Window { dusk: Some(from), dawn: Some(to) },
        Place::Sun { latitude, longitude } => match sun::sun_times(latitude, longitude, date.0, date.1, date.2) {
            Sun::Times { rise, set } => {
                let local = |utc: i32| (utc + offset_minutes).rem_euclid(i32::from(DAY)) as u16;
                Window { dusk: Some(local(set)), dawn: Some(local(rise)) }
            }
            Sun::MidnightSun => Window::day(),
            Sun::PolarNight => Window::night(),
        },
    }
}

/// Minutes forward from `from` to `to` on the clock, 0 to 1439.
fn since(from: u16, to: u16) -> u16 {
    (to + DAY - from % DAY) % DAY
}

/// The colour temperature at `minute` of the local day: 6500 by day, `night` by night.
pub fn kelvin_at(minute: u16, w: &Window, night: u16) -> u16 {
    let ramp = |done: u16| {
        let (day, night) = (f64::from(DAY_KELVIN), f64::from(night));
        (day - (day - night) * f64::from(done) / f64::from(RAMP_MINUTES)).round() as u16
    };
    let (Some(dusk), dawn) = (w.dusk, w.dawn) else { return DAY_KELVIN };
    let Some(dawn) = dawn else { return night };
    let down = since(dusk + DAY - RAMP_MINUTES, minute);
    if down <= RAMP_MINUTES {
        return ramp(down);
    }
    let up = since(dawn, minute);
    if up <= RAMP_MINUTES {
        return ramp(RAMP_MINUTES - up);
    }
    if since(dusk, minute) < since(dusk, dawn) { night } else { DAY_KELVIN }
}

/// The next minute, after `minute`, at which `kelvin_at` gives another value: the next minute
/// while a ramp runs, else the start of the next one. It wraps over midnight; None: nothing ever
/// changes (a constant window).
pub fn next_change(minute: u16, w: &Window) -> Option<u16> {
    change_after(minute, w, PROBE_KELVIN)
}

/// A night temperature to tell steps apart with when the real one is not at hand.
const PROBE_KELVIN: u16 = 4000;

fn change_after(minute: u16, w: &Window, night: u16) -> Option<u16> {
    let now = kelvin_at(minute, w, night);
    (1..=DAY).map(|step| (minute + step) % DAY).find(|&m| kelvin_at(m, w, night) != now)
}

/// A minute of a local day, with the offset of that day's clock (minutes east of UTC).
///
/// Two of them are compared as instants (`instant`), never as wall-clock minutes: a hold set before
/// the clocks change is read on the new clock. A `LocalMinute` the model gives back (a hold's end,
/// the next change) carries the offset of the `now` it was asked with, so it can be one hour off
/// across a change of the clocks. The glue turns it into a monotonic deadline with its own offset:
/// `instant()` minus the UTC minute of now, never by subtracting local minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMinute {
    pub date: (i32, u8, u8),
    /// 0 to 1439.
    pub minute: u16,
    pub offset: i32,
}

impl LocalMinute {
    /// Minutes of the local clock since 1970.
    fn stamp(&self) -> i64 {
        days_from_civil(self.date.0, self.date.1, self.date.2) * i64::from(DAY) + i64::from(self.minute)
    }

    /// The moment, in minutes since 1970 UTC: what two of them are compared and ordered by.
    pub fn instant(&self) -> i64 {
        self.stamp() - i64::from(self.offset)
    }

    /// The local minute of an instant on a clock `offset` minutes east of UTC.
    fn from_instant(instant: i64, offset: i32) -> LocalMinute {
        let local = instant + i64::from(offset);
        let days = local.div_euclid(i64::from(DAY));
        LocalMinute { date: civil_from_days(days), minute: local.rem_euclid(i64::from(DAY)) as u16, offset }
    }

    fn at_minute(&self, days_later: i64, minute: u16) -> LocalMinute {
        let days = days_from_civil(self.date.0, self.date.1, self.date.2) + days_later;
        LocalMinute { date: civil_from_days(days), minute, offset: self.offset }
    }
}

/// What the quick settings row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightRow {
    Auto,
    /// Held on until this minute of the day.
    OnUntil(u16),
    /// Held off until this minute of the day.
    OffUntil(u16),
    /// Another gamma client holds an output: alpheus does nothing.
    InUse,
}

impl fmt::Display for NightRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            NightRow::Auto => f.write_str("auto"),
            NightRow::OnUntil(m) => write!(f, "on until {:02}:{:02}", m / 60, m % 60),
            NightRow::OffUntil(m) => write!(f, "off until {:02}:{:02}", m / 60, m % 60),
            NightRow::InUse => f.write_str("in use"),
        }
    }
}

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

    /// Forces the opposite of what is in force, until the schedule next settles on that state: the
    /// next dusk to hold the night, the end of the next dawn to hold the day. A ramp stops at
    /// once at the chosen end. A toggle back to what the schedule gives is no hold at all.
    pub fn toggle(&mut self, now: LocalMinute) {
        let want_on = self.at(now) >= DAY_KELVIN;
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

    /// When the colour next changes: the hold's end while one stands, else the schedule's next
    /// step (tomorrow's window when it is past midnight). A day that never changes is looked at
    /// again at the next local midnight, so this is never None.
    pub fn next_change(&self, now: LocalMinute) -> Option<LocalMinute> {
        if let Some(h) = self.live(&now) {
            return Some(LocalMinute::from_instant(h.until.instant(), now.offset));
        }
        let midnight = now.at_minute(1, 0);
        let night = self.cfg.temperature;
        let today = self.window(&now, 0);
        let Some(step) = change_after(now.minute, &today, night) else { return Some(midnight) };
        if step > now.minute {
            return Some(now.at_minute(0, step));
        }
        let tomorrow = self.window(&now, 1);
        let first =
            if kelvin_at(0, &tomorrow, night) != kelvin_at(DAY - 1, &today, night) { Some(0) } else { change_after(0, &tomorrow, night) };
        Some(first.map_or(midnight, |m| now.at_minute(1, m)))
    }
}

#[cfg(test)]
mod tests;
