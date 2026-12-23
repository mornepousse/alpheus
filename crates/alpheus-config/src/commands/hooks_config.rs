//! `HooksConfig`, the `[hooks]` section, and its check.

use serde::Deserialize;

/// `[hooks]`: one argv per event, empty for none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HooksConfig {
    pub started: Vec<String>,
    pub theme_mode: Vec<String>,
    pub dnd: Vec<String>,
    pub battery_charge: Vec<String>,
    pub battery_level: Vec<String>,
    pub power_profile: Vec<String>,
    pub network: Vec<String>,
    pub vpn: Vec<String>,
    pub bluetooth: Vec<String>,
    pub privacy: Vec<String>,
    pub displays: Vec<String>,
    pub shield: Vec<String>,
    pub failed_units: Vec<String>,
}

impl HooksConfig {
    /// Every hook with its TOML key, in field order.
    pub fn commands(&self) -> [(&'static str, &[String]); 13] {
        [
            ("started", &self.started),
            ("theme_mode", &self.theme_mode),
            ("dnd", &self.dnd),
            ("battery_charge", &self.battery_charge),
            ("battery_level", &self.battery_level),
            ("power_profile", &self.power_profile),
            ("network", &self.network),
            ("vpn", &self.vpn),
            ("bluetooth", &self.bluetooth),
            ("privacy", &self.privacy),
            ("displays", &self.displays),
            ("shield", &self.shield),
            ("failed_units", &self.failed_units),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.commands().iter().all(|(_, c)| c.is_empty())
    }
}

/// `[hooks]` checked: a non-empty command has a non-blank program and no NUL in an argument.
pub(crate) fn check_hooks(h: &HooksConfig) -> Result<(), String> {
    for (key, command) in h.commands() {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("hooks.{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("hooks.{key}: an argument holds a NUL"));
        }
    }
    Ok(())
}
