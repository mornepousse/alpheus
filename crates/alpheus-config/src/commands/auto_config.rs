//! `[auto]`: which automatic behaviours are on. Every key is absent by default.

use crate::bar::needs::Needs;
use crate::commands::night_light_config::NightLightConfig;
use crate::commands::shield_auto::ShieldAuto;
use crate::commands::shield_config::ShieldConfig;
use crate::panels::quick_config::QuickConfig;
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
    pub fn needs(&self) -> Needs {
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
