//! The settings read from the user's files that more than one program shares.
//!
//! They are the bar's font, the launcher's terminals, the power menu's rows, a toggle's state, and
//! the keys on their way out. The control center's `config.toml` is read in `alpheus-center`.

pub mod font;
pub mod power_menu;
pub mod retired;
pub mod terminals;
pub mod toggle_state;
pub mod toml_errors;

#[cfg(test)]
mod tests;
