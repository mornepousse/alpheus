//! The card the prompts of alpheus draw: its rows, its painting, the field that edits a password
//! and the buffer that holds it.
//!
//! Never:
//! - log or `Debug` anything a user types or a request says;
//! - keep a password anywhere but in `secret::Secret`.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md.

pub mod card;
pub mod draw;
pub mod field;
pub mod harden;
pub mod log;
pub mod secret;
pub mod shell;
pub mod style;
pub mod turn;
