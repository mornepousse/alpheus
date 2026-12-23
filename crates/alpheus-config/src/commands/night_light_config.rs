//! `NightLightConfig`, the hours of `[auto.night_light]`.

use crate::commands::place::Place;
use serde::Deserialize;

/// `night_light = { ... }`: where the night starts and ends, and how warm it gets.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawNight")]
pub struct NightLightConfig {
    pub place: Place,
    /// Kelvin, 1000 to 6499: day is 6500, so a night at 6500 would be no night.
    pub temperature: u16,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawNight {
    latitude: Option<f64>,
    longitude: Option<f64>,
    from: Option<String>,
    to: Option<String>,
    temperature: u16,
}

impl Default for RawNight {
    fn default() -> Self {
        RawNight { latitude: None, longitude: None, from: None, to: None, temperature: 4000 }
    }
}

impl TryFrom<RawNight> for NightLightConfig {
    type Error = String;

    fn try_from(r: RawNight) -> Result<Self, String> {
        if !(1000..=6499).contains(&r.temperature) {
            return Err("auto.night_light.temperature: 1000 to 6499".into());
        }
        let sun = r.latitude.is_some() || r.longitude.is_some();
        if sun && (r.from.is_some() || r.to.is_some()) {
            return Err("auto.night_light: latitude and longitude, or from and to, not both".into());
        }
        let place = if sun {
            let (Some(latitude), Some(longitude)) = (r.latitude, r.longitude) else {
                return Err("auto.night_light: latitude and longitude go together".into());
            };
            if !(-90.0..=90.0).contains(&latitude) {
                return Err("auto.night_light.latitude: -90 to 90".into());
            }
            if !(-180.0..=180.0).contains(&longitude) {
                return Err("auto.night_light.longitude: -180 to 180".into());
            }
            Place::Sun { latitude, longitude }
        } else {
            let from = r.from.as_deref().map_or(Some(21 * 60), hhmm).ok_or("auto.night_light.from: HH:MM")?;
            let to = r.to.as_deref().map_or(Some(7 * 60), hhmm).ok_or("auto.night_light.to: HH:MM")?;
            if from == to {
                return Err("auto.night_light: from and to must differ".into());
            }
            Place::Hours { from, to }
        };
        Ok(NightLightConfig { place, temperature: r.temperature })
    }
}

/// `HH:MM` as minutes of the day.
fn hhmm(text: &str) -> Option<u16> {
    let (h, m) = text.split_once(':')?;
    if h.len() != 2 || m.len() != 2 || !(h.bytes().chain(m.bytes())).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
