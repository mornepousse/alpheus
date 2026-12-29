//! `HooksConfig`, the `[hooks]` section.

use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// `[hooks]`: one command per event, `[]` for none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HooksConfig {
    #[serde(deserialize_with = "optional")]
    pub started: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub theme_mode: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub dnd: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub battery_charge: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub battery_level: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub power_profile: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub network: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub vpn: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub bluetooth: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub privacy: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub displays: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub shield: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub failed_units: Option<Argv>,
}

impl HooksConfig {
    /// Every hook with its TOML key, in field order.
    pub fn commands(&self) -> [(&'static str, Option<&Argv>); 13] {
        [
            ("started", self.started.as_ref()),
            ("theme_mode", self.theme_mode.as_ref()),
            ("dnd", self.dnd.as_ref()),
            ("battery_charge", self.battery_charge.as_ref()),
            ("battery_level", self.battery_level.as_ref()),
            ("power_profile", self.power_profile.as_ref()),
            ("network", self.network.as_ref()),
            ("vpn", self.vpn.as_ref()),
            ("bluetooth", self.bluetooth.as_ref()),
            ("privacy", self.privacy.as_ref()),
            ("displays", self.displays.as_ref()),
            ("shield", self.shield.as_ref()),
            ("failed_units", self.failed_units.as_ref()),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.commands().iter().all(|(_, c)| c.is_none())
    }
}
