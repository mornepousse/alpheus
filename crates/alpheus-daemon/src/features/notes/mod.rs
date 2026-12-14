//! The quick notepad (quick notes): a hidden pad that `alpheus-launch --notes` toggles. The pure
//! parts live here: the text buffer, its soft wrap, the keys, the model and the view; then the
//! glue (`app`) and the Wayland side (`surface`).

mod app;
mod keys;
mod lines;
mod model;
mod paste;
mod store;
mod surface;
mod text;
mod view;

pub(crate) use app::NotesApp;
