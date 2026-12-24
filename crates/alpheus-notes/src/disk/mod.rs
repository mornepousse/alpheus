//! The notes files: read and written, what a pad keeps across a close, the switch that saves a tab before it loads the next.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod fingerprint;
pub mod keep;
pub mod moved;
pub mod store;
pub mod switch;

#[cfg(test)]
mod tests;
