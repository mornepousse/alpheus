//! The privacy indicators: their model (`alpheus-status`, `privacy/`) and the feature's objects on `App`.

pub mod app;
pub(crate) use app::{Follow, Out};
pub mod camera_app;
mod privacy_app;
pub(crate) use privacy_app::PrivacyApp;
