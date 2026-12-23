//! The media module: the players' model and the popup (`players/`) and the feature's object on `App`.

pub mod app;
mod media_app;
pub(crate) use media_app::MediaApp;
mod players;
pub use players::*;

#[cfg(test)]
mod tests;
