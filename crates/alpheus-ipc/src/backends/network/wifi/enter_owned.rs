//! `WifiEnterOwned`, what Enter on a network runs through the executor.

use alpheus_common::radios::quick_argv::{WifiEnter, wifi_enter_argv};

/// What Enter on a network runs through the executor (a secured, unsaved one is the window's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiEnterOwned {
    Disconnect { uuid: String },
    Saved { uuid: String },
    Open { ssid: String },
}

impl WifiEnterOwned {
    /// The panel's exact line.
    pub fn argv(&self) -> Vec<String> {
        wifi_enter_argv(match self {
            WifiEnterOwned::Disconnect { uuid } => WifiEnter::Disconnect { uuid },
            WifiEnterOwned::Saved { uuid } => WifiEnter::Saved { uuid },
            WifiEnterOwned::Open { ssid } => WifiEnter::Open { ssid },
        })
    }
}
