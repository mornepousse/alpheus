//! `Check`, a health check declared in `config.toml`.

use serde::Deserialize;

/// A check the user declared: `run` an argv, exit 0 is fine; `fix` is shown, never run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// 1 to 40 characters, no control character.
    pub name: String,
    pub run: Vec<String>,
    /// At most 200 characters.
    pub fix: Option<String>,
}
