//! `WifiState`, the quick panel's Wi-Fi, only while the panel is open.

use crate::network::wifi::wifi_device::WifiDevice;

/// The quick panel's Wi-Fi, only while the panel is open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WifiState {
    /// NetworkManager's WirelessEnabled.
    pub enabled: bool,
    /// None: no Wi-Fi device, no NetworkManager, or its read failed (the row hides).
    pub device: Option<WifiDevice>,
    /// Read before an outage of another domain (BlueZ, UPower, the power profile) and resent
    /// unchanged for its backoff (F4): shown as is, never enough to delete a profile.
    pub stale: bool,
}
