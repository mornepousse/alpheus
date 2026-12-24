//! The clipboard history (docs/features/clipboard.md): the Wayland side; the pure parts are
//! `alpheus_launcher_kit::clipboard`.

pub(crate) mod app;
pub(crate) mod control;
pub(crate) mod device;
mod offer_data;
mod reading;
mod slot;

pub(crate) use app::{clear_verb, start_line};

#[cfg(test)]
mod tests;
