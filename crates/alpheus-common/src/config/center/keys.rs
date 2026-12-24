//! `KeysConfig`, `config.toml`'s `[keys]` table.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeysConfig {
    /// D/H/T/N = left/down/up/right (hjkl positions on a Dvorak layout). Off by default: a
    /// shareable product does not assume one keyboard layout.
    pub dvorak_nav: bool,
    /// Overrides: action name → keys (replace the defaults).
    pub bindings: BTreeMap<String, Vec<String>>,
}
