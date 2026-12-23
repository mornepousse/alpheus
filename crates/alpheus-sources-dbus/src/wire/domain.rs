//! `Domain`, one system service the D-Bus thread follows, and the list of them all.

/// Every domain, in reading order.
pub const DOMAINS: [Domain; 5] = [Domain::Network, Domain::Bluetooth, Domain::Battery, Domain::Power, Domain::Units];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Network,
    Bluetooth,
    Battery,
    Power,
    /// systemd's failed-units count.
    Units,
}
