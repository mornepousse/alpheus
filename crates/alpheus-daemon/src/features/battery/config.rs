//! `[battery]`: how the peripherals show, when the laptop warns, the charge limit.

use crate::config::ModuleId;
use serde::Deserialize;

/// How a battery segment shows up (reason not recorded): every peripheral
/// with a real percentage defaults to "always" (today's behaviour); one that
/// only reports a coarse UPower `BatteryLevel` defaults to "low" (today's
/// behaviour: hidden unless Low, Critical or Action).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BatteryVisibility {
    Always,
    Low,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BatteryConfig {
    /// Peripherals with a real percentage: shown always by default, warn below 20 % and error
    /// below 10 %, as the laptop's own battery (`segments::charge_state`).
    pub peripherals: BatteryVisibility,
    /// Peripherals that only report a coarse level: "always" shows the bare
    /// icon (error tint when low, normal otherwise), "low" (default) shows
    /// it only when Low, Critical or Action, "never" hides it.
    pub coarse: BatteryVisibility,
    /// Percentages at which the discharging laptop battery notifies (sorted descending and
    /// de-duplicated at load, 1 to 99); the lowest is critical; empty turns it off.
    pub warn: Vec<u8>,
    /// UPower's charge limit: unset, never touched; `true`, turned on at start (and the quick
    /// panel's one-shot full charge); `false`, turned off. Needs the `battery` module.
    pub charge_limit: Option<bool>,
}

impl Default for BatteryConfig {
    fn default() -> Self {
        BatteryConfig { peripherals: BatteryVisibility::Always, coarse: BatteryVisibility::Low, warn: vec![20, 10, 5], charge_limit: None }
    }
}

impl BatteryConfig {
    /// The section as the bar keeps it: `warn` sorted descending and de-duplicated. The refusals come
    /// first, `charge_limit` before `warn`.
    pub fn checked(mut self, modules: &[ModuleId]) -> Result<BatteryConfig, String> {
        if self.charge_limit.is_some() && !modules.contains(&ModuleId::Battery) {
            return Err("battery.charge_limit needs \"battery\" in modules".into());
        }
        if let Some(w) = self.warn.iter().find(|w| !(1..=99).contains(*w)) {
            return Err(format!("battery.warn: {w} out of range 1 to 99"));
        }
        self.warn.sort_unstable_by(|a, b| b.cmp(a));
        self.warn.dedup();
        Ok(self)
    }
}
