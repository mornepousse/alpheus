//! `VpnProfile`, a saved VPN profile.

use crate::network::vpn::vpn_kind::VpnKind;

/// A saved VPN profile: name (cleaned, capped), uuid, kind, when last used (`timestamp`, 0 unknown)
/// and whether one of its secrets is asked at connection time (a `*-flags` of 1, 2 or 3 without 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnProfile {
    pub uuid: String,
    pub name: String,
    pub kind: VpnKind,
    pub last_used: u64,
    pub asks: bool,
}
