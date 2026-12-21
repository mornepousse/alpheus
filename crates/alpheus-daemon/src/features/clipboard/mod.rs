//! The clipboard history (docs/features/clipboard.md): the pure parts, then the Wayland side.

pub(crate) mod app;
pub(crate) mod control;
pub(crate) mod device;
pub mod history;
pub mod offer;

pub(crate) use app::{clear_verb, start_line};
