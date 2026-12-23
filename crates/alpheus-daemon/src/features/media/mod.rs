//! The media module: the players' model and the popup (`players/`) and the feature's object on `App`.

pub mod app;
mod media_app;
use alpheus_status::media as players;
pub(crate) use media_app::MediaApp;
pub use players::*;

#[cfg(test)]
mod tests;
