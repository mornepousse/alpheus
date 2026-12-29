//! `ShieldAuto`, the `[auto.shield]` table.

use serde::Deserialize;

/// `shield = { trusted_wifi = [...] }`: SSIDs compared exactly, case included.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldAuto {
    #[serde(default)]
    pub trusted_wifi: Vec<String>,
}
