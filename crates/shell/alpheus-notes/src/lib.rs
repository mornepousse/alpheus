//! The notepad's pure half: the text, the model of one pad, the tabs and their files, the drawing.
//!
//! It holds the text and its lines, the marks, the keys, the model of one pad, the tabs and their
//! files, the switch between them, what a pad keeps across a close, and the drawing.
//!
//! Never: a Wayland object, the loop or the daemon's socket; log a note's text or a file's name.
//! See: docs/features/notes.md

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod disk;
pub mod draw;
pub mod edit;
pub mod tabs;
pub mod text;
