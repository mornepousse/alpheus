//! `Connection`, an active connection as `nmcli` lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub name: String,
    /// Readable label: Wi-Fi, Ethernet, WireGuard…
    pub kind: String,
    pub device: String,
}
