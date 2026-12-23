//! The media module: the players' model and the popup (`alpheus-status`, `media/`) and the feature's object on `App`.

pub mod app;
mod media_app;
use alpheus_status::media as players;
pub(crate) use media_app::MediaApp;
pub use players::{Control, MAX_PLAYERS, MediaView, view};
pub(crate) use players::{MediaAction, MediaPopup, Player, Players, Status, popup};
#[cfg(test)]
pub(crate) use players::{PositionSync, Value};

#[cfg(test)]
mod tests;
