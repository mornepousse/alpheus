//! `EnterKind`, what Enter does on a network, and the one decision of it.

use crate::backends::network::wifi::security::WifiSecurity;
use crate::backends::network::wifi_enter::EnterView;
use alpheus_common::radios::quick_argv::refused;

/// What Enter does on a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterKind {
    /// The one the radio is on: disconnect.
    Connected,
    /// A saved profile: bring it up, whatever its name.
    Saved,
    /// No key, a name nmcli can take: connect.
    Open,
    /// A new password network: ask for the password.
    Secured,
    /// Enterprise, WEP, other, or a name that cannot be an argument: `More…`.
    Unsupported,
}

/// Connected, then saved, then by whether nmcli can take the name, then by security.
pub fn enter_kind(v: &EnterView<'_>) -> EnterKind {
    if v.active {
        return EnterKind::Connected;
    }
    if v.saved {
        return EnterKind::Saved;
    }
    if v.lossy || refused(v.ssid) {
        return EnterKind::Unsupported;
    }
    match v.security {
        WifiSecurity::Open => EnterKind::Open,
        WifiSecurity::Psk => EnterKind::Secured,
        WifiSecurity::Other => EnterKind::Unsupported,
    }
}
