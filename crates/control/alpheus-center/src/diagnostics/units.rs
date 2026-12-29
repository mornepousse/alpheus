//! `systemctl list-units --failed --output=json`.
//!
//! Never:
//! - launch a tool or open a file: the backend does that, and these only read what it printed;
//! - keep a field the view does not show: what journald or `coredumpctl` adds is dropped at the
//!   parse, so a secret in the environment or a command line is never carried;
//! - trust a text: everything from outside passes `text::clean_line` before it is kept.
//!
//! See: docs/features/control-center.md ("Diag"), docs/decisions.md (the Diag entries),
//! AGENTS.md ("No private data in fixtures or logs").

use super::names::valid_unit;
use alpheus_common::text::clean_line;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedUnit {
    pub unit: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    pub description: String,
}

/// The most units kept.
pub const MAX_UNITS: usize = 256;

/// The failed units of `list-units --failed --output=json`, at most MAX_UNITS (see `parse_units`).
pub fn parse_failed(json: &[u8]) -> Result<Vec<FailedUnit>, String> {
    parse_units(json, MAX_UNITS)
}

/// The units of `list-units --output=json`, at most `max`; a unit whose name fails `valid_unit`
/// is dropped, every other text cleaned to 200 characters.
pub fn parse_units(json: &[u8], max: usize) -> Result<Vec<FailedUnit>, String> {
    let list: Vec<serde_json::Value> = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let text = |v: &serde_json::Value, key: &str| clean_line(v.get(key).and_then(|x| x.as_str()).unwrap_or(""), 200);
    Ok(list
        .iter()
        .filter_map(|v| {
            // The raw name is checked, not a cleaned (cut) one: a valid name is plain ASCII, so there
            // is nothing to clean, and a 201..=256 byte unit must not vanish.
            let unit = v.get("unit").and_then(|x| x.as_str()).unwrap_or("");
            valid_unit(unit).then(|| FailedUnit {
                unit: unit.to_string(),
                load: text(v, "load"),
                active: text(v, "active"),
                sub: text(v, "sub"),
                description: text(v, "description"),
            })
        })
        .take(max)
        .collect())
}
