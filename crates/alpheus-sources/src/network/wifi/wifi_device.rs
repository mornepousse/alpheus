//! `WifiDevice`, the first Wi-Fi device NetworkManager lists.

use crate::network::wifi::access_point::AccessPoint;
use crate::network::wifi::saved_wifi::SavedWifi;

/// The first Wi-Fi device NetworkManager lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiDevice {
    /// NMDeviceState: 100 activated, 40 to 90 activating, 120 failed, 30 disconnected…
    pub state: u32,
    /// The access point it is on (ActiveAccessPoint); None: "/".
    pub active: Option<AccessPoint>,
    /// Its active connection's uuid (`connection down uuid …`).
    pub active_uuid: Option<String>,
    /// Some only with the detail open (`WifiScope::Detail`): at most 64 read, hidden ones left out.
    pub access_points: Option<Vec<AccessPoint>>,
    /// Some only with the detail open: the saved Wi-Fi profiles, at most 64 connections read.
    pub saved: Option<Vec<SavedWifi>>,
}
