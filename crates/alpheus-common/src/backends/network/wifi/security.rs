//! `WifiSecurity`, what a network asks of the person who joins it.

/// What a network asks of the person who joins it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSecurity {
    Open,
    /// A password (WPA or WPA3 personal): `nmcli --ask` takes it.
    Psk,
    /// Enterprise, WEP or anything else the panel does not handle either.
    Other,
}
