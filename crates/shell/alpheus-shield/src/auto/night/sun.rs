//! Sunrise and sunset by NOAA's general solar position, offline and with no dependency.
//!
//! It uses the fractional-year series. Pure. Never: a network lookup; a result the caller cannot tell from a day
//! with no sunrise or no sunset (`Sun::MidnightSun`, `Sun::PolarNight`).

use alpheus_base::sys::clock::days_from_civil;

/// The sun's zenith at sunrise and sunset: 90 degrees plus refraction and the solar radius.
const ZENITH_DEGREES: f64 = 90.833;

/// What the sun does on one date at one place.
#[expect(clippy::enum_variant_names, reason = "the names are the astronomers'")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sun {
    /// Minutes from 00:00 UTC of that date; either may be negative or 1440 and over.
    Times { rise: i32, set: i32 },
    /// The sun does not set.
    MidnightSun,
    /// The sun does not rise.
    PolarNight,
}

/// Sunrise and sunset of `year`-`month`-`day` at `latitude`, `longitude` (degrees, east positive).
pub fn sun_times(latitude: f64, longitude: f64, year: i32, month: u8, day: u8) -> Sun {
    let day_of_year = days_from_civil(year, month, day) - days_from_civil(year, 1, 1);
    let g = std::f64::consts::TAU / 365.0 * day_of_year as f64;
    let equation = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let declination = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let lat = latitude.to_radians();
    let cos_hour = ZENITH_DEGREES.to_radians().cos() / (lat.cos() * declination.cos()) - lat.tan() * declination.tan();
    if cos_hour > 1.0 {
        return Sun::PolarNight;
    }
    if cos_hour < -1.0 {
        return Sun::MidnightSun;
    }
    let hour_degrees = cos_hour.acos().to_degrees();
    let noon = 720.0 - 4.0 * longitude - equation;
    Sun::Times { rise: (noon - 4.0 * hour_degrees).round() as i32, set: (noon + 4.0 * hour_degrees).round() as i32 }
}
