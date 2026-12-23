//! The media module: the players' model and the popup (`alpheus-status`, `media/`) and the feature's object on `App`.

pub mod app;
mod media_app;
use alpheus_status::media as players;
pub(crate) use media_app::MediaApp;
use players::popup;

#[cfg(test)]
mod tests;
