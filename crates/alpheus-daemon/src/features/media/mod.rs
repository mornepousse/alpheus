//! The media module's glue: the feature's object on `App`.
//!
//! The players' model and the popup are in `alpheus-status` (`media/`).

pub mod app;
mod media_app;
use alpheus_status::media as players;
pub(crate) use media_app::MediaApp;
use players::popup;

#[cfg(test)]
mod tests;
