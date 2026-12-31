//! `CustomSlotConfig`, a push-driven custom bar slot (`[[custom]]` in `bar.toml`).

use alpheus_common::exec::argv::{Argv, optional};
use alpheus_ipc::launcher_ipc::verbs::custom::{CUSTOM_ID_MAX, CUSTOM_TTL_MAX, custom_id_ok};
use serde::Deserialize;

/// Maximum number of `[[custom]]` slots accepted in `bar.toml`.
pub const CUSTOM_SLOTS_MAX: usize = 8;

/// One declared custom slot of the `custom` bar module.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CustomSlotConfig {
    /// Slot identifier (`1..=24` ASCII `a-z`, `0-9`, `-`, `_`), unique across `[[custom]]`.
    pub id: String,
    /// Optional expiry in seconds (`0` = never expires, `1..=86400` = cleared after that many seconds).
    pub ttl: u64,
    #[serde(deserialize_with = "optional")]
    pub left: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub middle: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub right: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub wheel_up: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub wheel_down: Option<Argv>,
}

impl CustomSlotConfig {
    /// Whether any pointer button or wheel direction is bound on this slot.
    pub fn has_binding(&self) -> bool {
        self.left.is_some() || self.middle.is_some() || self.right.is_some() || self.wheel_up.is_some() || self.wheel_down.is_some()
    }
}

/// Validates `[[custom]]`: at most `CUSTOM_SLOTS_MAX` entries, valid unique ids, `ttl <= CUSTOM_TTL_MAX`.
pub(crate) fn check_custom(slots: &[CustomSlotConfig]) -> Result<(), String> {
    if slots.len() > CUSTOM_SLOTS_MAX {
        return Err(format!("custom: {} configured, at most {CUSTOM_SLOTS_MAX}", slots.len()));
    }
    for (i, slot) in slots.iter().enumerate() {
        if !custom_id_ok(&slot.id) {
            return Err(format!("custom[{i}].id must be 1 to {CUSTOM_ID_MAX} lowercase ASCII letters, digits, '-' or '_'"));
        }
        if slots.iter().take(i).any(|prev| prev.id == slot.id) {
            return Err(format!("custom[{i}].id {:?} is used twice", slot.id));
        }
        if slot.ttl > CUSTOM_TTL_MAX {
            return Err(format!("custom[{i}].ttl {} out of range 0 to {CUSTOM_TTL_MAX}", slot.ttl));
        }
    }
    Ok(())
}
