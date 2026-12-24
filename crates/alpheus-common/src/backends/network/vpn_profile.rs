//! `VpnProfile`, a saved VPN or WireGuard profile.

/// A saved VPN or WireGuard profile, as the quick panel lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnProfile {
    pub name: String,
    pub uuid: String,
    pub active: bool,
}
