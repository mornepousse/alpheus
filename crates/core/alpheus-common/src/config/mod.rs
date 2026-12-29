//! The settings read from the user's files that more than one program shares.
//!
//! They are the bar's font and a toggle's state. The control center's `config.toml` is read in
//! `alpheus-center`, the keys on their way out are listed in `alpheus-config`.

pub mod font;
pub mod toggle_state;
pub mod toml_errors;

#[cfg(test)]
mod tests;
