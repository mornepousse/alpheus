//! The notes files: read and written, and the switch from one tab to the next.
//!
//! It also holds what a pad keeps across a close, and the switch saves a tab before it loads the next.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod append;
pub mod fingerprint;
pub mod keep;
pub mod moved;
pub mod store;
pub mod switch;

#[cfg(test)]
mod tests;
