//! The quick notepad: a hidden pad that `alpheus-launch --notes` toggles.
//!
//! See: docs/features/notes.md

mod app;
mod keep;
mod keys;
mod lines;
mod marks;
mod model;
mod paste;
mod store;
mod surface;
mod switch;
mod tabs;
#[cfg(test)]
mod tests;
mod text;
mod view;

pub(crate) use app::NotesApp;
