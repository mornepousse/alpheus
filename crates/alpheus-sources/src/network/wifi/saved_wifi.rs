//! `SavedWifi`, a saved Wi-Fi profile: its uuid and SSID, never its secrets.

/// A saved Wi-Fi profile: its uuid and SSID only, never its secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWifi {
    pub uuid: String,
    pub ssid: Vec<u8>,
}
