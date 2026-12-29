//! Optional configuration: ~/.config/alpheus/config.toml. Safe defaults
//! without a file; invalid file = defaults + a warning on the status line
//! (never a stop).
//!
//! Never:
//! - stop on a bad file: the defaults apply with a warning on the status line;
//! - read it again: it is read when the control center starts.
//!
//! See: docs/configuration.md (`config.toml`), docs/features/control-center.md.

pub mod check;
pub mod commands;
pub mod diagnostics;
pub mod keys;

#[cfg(test)]
mod tests;

use alpheus_common::config::toml_errors::with_line;
use commands::CommandsConfig;
use diagnostics::DiagnosticsConfig;
use keys::KeysConfig;
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub keys: KeysConfig,
    pub commands: CommandsConfig,
    pub diagnostics: DiagnosticsConfig,
}

impl Config {
    /// Absent → defaults with no message; unreadable or invalid → defaults + a message.
    pub fn load(path: &Path) -> (Config, Option<String>) {
        match alpheus_common::files::read::read_bounded(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), None),
            Err(e) => (Config::default(), Some(format!("config.toml unreadable: {e}"))),
            Ok(s) => match toml::from_str::<Config>(&s) {
                Ok(mut c) => {
                    let warnings = c.diagnostics.normalise();
                    (c, (!warnings.is_empty()).then(|| warnings.join("; ")))
                }
                Err(e) => (Config::default(), Some(format!("invalid config.toml: {}", with_line(&s, &e)))),
            },
        }
    }
}
