//! The `[tools]` tables of launcher.toml: their structure, validation and bounds.
//!
//! The tables are `[tools]`, `[[tools.category]]` and `[[tools.entry]]`. Pure: no thread, no command, no log (the bound
//! notes go through a callback the caller logs).

pub mod builtin_commands;
pub mod category_config;
pub mod entry_config;
pub mod limits;
#[cfg(test)]
mod tests;
pub mod tools_config;
pub mod validate;
