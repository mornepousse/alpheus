//! The quick notepad: a hidden pad that `alpheus-launch --notes` toggles.
//! The pure half (the text, the model of one pad, the tabs and their files, the drawing) is the crate
//! `alpheus-notes` (`pad/`); this folder is the glue: the pad's object on `App`, its surface, the paste.
//!
//! See: docs/features/notes.md

mod app;
mod paste;
mod surface;
#[cfg(test)]
mod tests;

pub(crate) use app::NotesApp;
