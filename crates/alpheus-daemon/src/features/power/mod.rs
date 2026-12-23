//! The power menu: its rows and keys (`menu/`) and the feature's object on `App`.

pub mod app;
mod power_app;
pub(crate) use power_app::PowerApp;
mod menu;
pub use menu::*;
