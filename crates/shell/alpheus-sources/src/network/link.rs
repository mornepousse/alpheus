//! `Link`, the kind of the primary connection.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Wifi,
    Ethernet,
    Vpn,
    Other,
}
