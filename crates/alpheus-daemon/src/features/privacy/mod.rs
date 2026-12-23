//! The privacy indicators: their model (`alpheus-status`, `privacy/`) and the feature's objects on `App`.

pub mod app;
pub(crate) use app::{Follow, Out};
pub mod camera_app;
mod privacy_app;
use alpheus_status::privacy as indicators;
#[cfg(test)]
pub(crate) use indicators::OFF_DELAY;
pub use indicators::{Capture, Indicator, camera};
pub(crate) use indicators::{Privacy, RenderPopup};
pub(crate) use privacy_app::PrivacyApp;
