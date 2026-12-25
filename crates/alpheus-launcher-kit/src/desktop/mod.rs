//! `.desktop` files (Desktop Entry Specification 1.5), the parts the launcher uses.
//!
//! They are entries and
//! actions, escapes, localized keys, the visibility keys, `Exec` quoting and field codes. Hand-written
//! rather than a crate: lenient where real files are sloppy, strict where a mistake launches the wrong thing.
//!
//! See: docs/features/launcher.md ("How it is built").

pub mod bad_exec;
pub mod desktop_action;
pub mod desktop_entry;
pub mod exec_context;
pub mod locale;
pub mod parse;
pub mod parse_env;
#[cfg(test)]
mod tests;
pub mod verdict;
