//! The clipboard history (docs/features/clipboard.md), the Wayland side.
//!
//! The pure parts are `alpheus_launcher_kit::clipboard`.

pub(crate) mod app;
pub(crate) mod control;
mod destroy;
pub(crate) mod device;
mod history_edit;
mod offer_data;
mod reading;
mod slot;

pub(crate) use app::{clear_verb, start_line};

#[cfg(test)]
mod tests;
