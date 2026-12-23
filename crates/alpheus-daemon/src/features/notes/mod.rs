//! The quick notepad: a hidden pad that `alpheus-launch --notes` toggles.
//!
//! See: docs/features/notes.md

mod app;
mod pad;
mod paste;
mod surface;
#[cfg(test)]
mod tests;

pub(crate) use app::NotesApp;
