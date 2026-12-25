//! The sections of `bar.toml` for what the bar runs.
//!
//! A click, a binding, a hook, the captures, the shield, the automatic rules.

pub mod actions_config;
pub mod auto_config;
pub mod binding;
pub mod button_bindings;
pub mod captures_config;
pub mod hooks_config;
pub mod night_light_config;
pub mod place;
pub mod shield_auto;
pub mod shield_config;
#[cfg(test)]
mod tests;
pub mod verb;
