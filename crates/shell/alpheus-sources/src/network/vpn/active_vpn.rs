//! `ActiveVpn`, an active VPN connection: its profile's uuid and its state.

/// An active VPN connection: its profile's uuid and NMActiveConnectionState.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVpn {
    pub uuid: String,
    pub state: u32,
}
