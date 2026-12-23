//! The power menu: its rows and keys (`alpheus-popups`, `power/`) and the feature's object on `App`.

pub mod app;
mod power_app;
use alpheus_popups::power as menu;
#[cfg(test)]
pub(crate) use menu::power_refusal;
pub use menu::{Power, PowerAction, PowerEntry};
pub(crate) use menu::{countdown_log, position_digit, power_open_refusal};
pub(crate) use power_app::PowerApp;
