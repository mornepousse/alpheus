//! The pad drawn as rows of cells, and its title row's tabs.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod look;
pub mod palette;
pub mod row;
pub mod sidebar;
pub mod span;
pub mod view;

#[cfg(test)]
mod tests;
