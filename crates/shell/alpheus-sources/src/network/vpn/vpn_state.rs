//! `VpnState`, what the quick panel's VPN reading holds.

use crate::network::vpn::active_vpn::ActiveVpn;
use crate::network::vpn::vpn_profile::VpnProfile;

/// What the quick panel's VPN reading holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VpnState {
    pub profiles: Vec<VpnProfile>,
    pub active: Vec<ActiveVpn>,
}
