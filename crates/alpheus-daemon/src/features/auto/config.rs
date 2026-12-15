//! `[auto]`: which automatic behaviours are on. Every key is absent by default.

use crate::config::{QuickConfig, ShieldConfig};
use crate::modules::Needs;
use serde::Deserialize;

/// `[auto]`, as the bar keeps it (`checked`).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AutoConfig {
    /// The night light by the clock or the sun, through the compositor's gamma.
    pub night_light: Option<NightLightConfig>,
    /// The battery percent, 5 to 50, at or under which a discharging laptop saves power.
    pub power_saver: Option<u8>,
    /// Shield on a Wi-Fi that is not trusted.
    pub shield: Option<ShieldAuto>,
    /// Pause on a Bluetooth headset's disconnection, resume when it comes back.
    pub headset_pause: bool,
}

/// `night_light = { ... }`: where the night starts and ends, and how warm it gets.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawNight")]
pub struct NightLightConfig {
    pub place: Place,
    /// Kelvin, 1000 to 6499: day is 6500, so a night at 6500 would be no night.
    pub temperature: u16,
}

/// When the night is: by the sun at a place, or by the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Sun {
        latitude: f64,
        longitude: f64,
    },
    /// Minutes of the local day.
    Hours {
        from: u16,
        to: u16,
    },
}

/// `shield = { trusted_wifi = [...] }`: SSIDs compared exactly, case included.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldAuto {
    #[serde(default)]
    pub trusted_wifi: Vec<String>,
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

/// `HH:MM` as minutes of the day.
fn hhmm(text: &str) -> Option<u16> {
    let (h, m) = text.split_once(':')?;
    if h.len() != 2 || m.len() != 2 || !(h.bytes().chain(m.bytes())).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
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

impl AutoConfig {
    /// The section as the bar keeps it, after the refusals that need the rest of the file.
    pub fn checked(self, shield: &ShieldConfig, quick: &QuickConfig) -> Result<AutoConfig, String> {
        if self.power_saver.is_some_and(|p| !(5..=50).contains(&p)) {
            return Err("auto.power_saver: 5 to 50".into());
        }
        if self.shield.is_some() && !shield.configured() {
            return Err("auto.shield needs [shield]".into());
        }
        if self.night_light.is_some() && !quick.night_light.toggle.is_empty() {
            return Err("auto.night_light and quick.night_light: set one".into());
        }
        Ok(self)
    }

    /// The sources the keys ask for; the night light needs none, it is Wayland only.
    pub(crate) fn needs(&self) -> Needs {
        let mut needs = Needs::NONE;
        if self.power_saver.is_some() {
            needs = needs.or(Needs::BATTERY).or(Needs::POWER_PROFILE);
        }
        if self.shield.is_some() {
            needs = needs.or(Needs::NETWORK);
        }
        if self.headset_pause {
            needs = needs.or(Needs::SOUND).or(Needs::MEDIA);
        }
        needs
    }
}

#[cfg(test)]
mod tests;
