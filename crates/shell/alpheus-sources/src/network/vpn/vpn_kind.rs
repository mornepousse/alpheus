//! `VpnKind`, a VPN profile's kind: WireGuard or a plugin's.

/// A VPN profile's kind: WireGuard (`wireguard`) or a plugin's (`vpn`: OpenVPN…).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnKind {
    WireGuard,
    Plugin,
}
