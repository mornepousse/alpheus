//! launcher.toml, optional, read at each open of the launcher. Absent: defaults, no message. Invalid:
//! defaults and one line in the daemon's log, never an abort.
//!
//! See: docs/configuration.md (every key and default).

pub mod file_action_config;
pub mod files_config;
pub mod launcher_config;
pub mod prefixes;
pub mod saved;
pub mod skin_tone;
pub mod snippets;
pub mod source_config;
#[cfg(test)]
mod tests;
