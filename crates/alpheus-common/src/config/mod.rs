//! The settings read from the user's files that more than one program shares.
//!
//! They are `config.toml`, the bar's font, the launcher's terminals, the power menu's rows, a
//! toggle's state, and the keys on their way out.

pub mod center;
pub mod font;
pub mod power_menu;
pub mod retired;
pub mod terminals;
pub mod toggle_state;
mod toml_message;

pub(crate) use toml_message::toml_message;

#[cfg(test)]
mod tests;
