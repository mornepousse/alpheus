//! The pad's tabs: the list, the files' names, a tab's name, the moves between tabs.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

pub mod files;
pub mod list;
pub mod messages;
pub mod name;
pub mod tab;
pub mod tab_move;

#[cfg(test)]
mod tests;
