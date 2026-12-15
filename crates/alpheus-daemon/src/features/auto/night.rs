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

use super::Place;
use ramp::DAY_KELVIN;
pub use ramp::fill_ramp;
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
    const PROBE: u16 = 4000;
    let now = kelvin_at(minute, w, PROBE);
    (1..=DAY).map(|step| (minute + step) % DAY).find(|&m| kelvin_at(m, w, PROBE) != now)
}

#[cfg(test)]
mod tests;
