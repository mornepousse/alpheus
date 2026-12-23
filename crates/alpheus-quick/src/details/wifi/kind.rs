//! `Kind`, what Enter does on a network of the Wi-Fi detail.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

/// What Enter does on a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The one the device is on: disconnect, by its active connection's uuid (None: not known).
    Connected(Option<String>),
    /// A saved profile (by uuid): whatever its SSID.
    Saved(String),
    /// No key, an SSID nmcli can take.
    Open,
    /// WPA personal, not saved: the password field.
    Secured,
    /// 802.1X, WEP, other, or an SSID that cannot be an argument: `More…` instead.
    Unsupported,
}
