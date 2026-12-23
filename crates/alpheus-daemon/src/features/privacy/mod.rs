//! The privacy indicators: their model (`indicators/`) and the feature's objects on `App`.

pub mod app;
pub(crate) use app::{Follow, Out};
pub mod camera_app;
mod privacy_app;
use alpheus_status::privacy as indicators;
pub use indicators::*;
pub(crate) use privacy_app::PrivacyApp;
