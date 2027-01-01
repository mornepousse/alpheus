//! What a key does to a pad: the keys it understands, and the model of one pad.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod keys;
pub mod motion;
pub mod notes;
pub mod notes_outcome;
pub mod palette;
pub mod refusal;
pub mod sidebar;
pub mod undo;

#[cfg(test)]
mod tests;
