//! The `[prefixes]` table of launcher.toml: the keys that switch the launcher's mode.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prefixes {
    pub commands: String,
    pub windows: String,
    /// The Tools menu's jump; empty turns it off and exempts it from the rules.
    pub tools: String,
}

impl Default for Prefixes {
    fn default() -> Self {
        Prefixes { commands: ">".into(), windows: "w ".into(), tools: "/".into() }
    }
}
