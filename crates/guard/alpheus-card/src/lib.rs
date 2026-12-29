//! The card the prompts of alpheus draw, one folder per role.
//!
//! It holds its rows, its painting, the field that edits a password and the buffer that holds it.
//!
//! Never:
//! - log or `Debug` anything a user types or a request says;
//! - keep a password anywhere but in `secret::Secret`.
//!
//! See: docs/features/keyring-prompt.md.

pub mod card;
pub mod harden;
pub mod input;
pub mod log;
pub mod paint;
pub mod screen;
pub mod secret;

#[cfg(test)]
mod tests;
