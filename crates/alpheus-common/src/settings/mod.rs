//! What the control center can set in the daemon's configuration, as one table of keys.
//!
//! The two sides share that table (`keys`).
//!
//! Never:
//! - accept a key that is not in the table: the daemon refuses it, the center draws nothing for it;
//! - hold a value: the table says what a key is, never what it is set to.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (the Settings tab).

pub mod keys;

#[cfg(test)]
mod tests;
