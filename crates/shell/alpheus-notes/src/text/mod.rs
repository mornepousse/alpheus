//! The pad's text: the buffer, its soft wrap, and the marks and boxes read from its lines.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod box_at;
pub mod clean;
pub mod fit;
pub mod lines;
pub mod lists;
pub mod marks;
pub mod math;
pub mod pad;
pub mod spans;
pub mod summary;

#[cfg(test)]
mod tests;
