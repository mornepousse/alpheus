//! `Saved`, a saved connection the panel reads: Wi-Fi or VPN, never a secret.

use crate::network::vpn::vpn_profile::VpnProfile;
use crate::network::wifi::saved_wifi::SavedWifi;

/// A saved connection the panel reads from `GetSettings`: Wi-Fi or VPN, never a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Wifi(SavedWifi),
    Vpn(VpnProfile),
}
