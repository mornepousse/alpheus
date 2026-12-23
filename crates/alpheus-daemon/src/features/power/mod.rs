//! The power menu: its rows and keys (`alpheus-popups`, `power/`) and the feature's object on `App`.

pub mod app;
mod power_app;
use alpheus_popups::power as menu;
pub(crate) use menu::position_digit;
pub use menu::{Power, PowerAction, PowerEntry};
pub(crate) use power_app::PowerApp;
