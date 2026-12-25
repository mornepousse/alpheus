//! What carries the machine, as automatic Shield judges it, with no network's name in it.
//!
//! It is the verdict the system bus's reader
//! hands over.
//!
//! Pure data. `alpheus-sources-dbus` reads it (`dbus/uplink`), the bar's `Msg::Uplink` carries it,
//! the daemon's automatic Shield judges it; so the bar links no D-Bus.
//!
//! Never:
//! - hold an SSID: the comparison is made by the reader, and only its verdict is kept here.
//!
//! See: docs/features/auto.md ("Shield").

/// What carries the machine, as automatic Shield judges it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uplink {
    /// No activated Wi-Fi or Ethernet connection (a VPN alone included), or no NetworkManager.
    Offline,
    /// A cable. `id`: the number ending the active connection's path.
    Ethernet { id: u32 },
    /// A Wi-Fi, which decides when a cable is up too. `trusted`: its SSID is in the user's list.
    Wifi { id: u32, trusted: bool },
}
