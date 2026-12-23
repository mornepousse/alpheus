//! The power menu: its rows and keys (`menu/`) and the feature's object on `App`.

pub mod app;
mod power_app;
use alpheus_popups::power as menu;
pub use menu::*;
pub(crate) use power_app::PowerApp;
