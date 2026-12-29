//! `Pick`, the Wi-Fi detail's selection, kept by the SSID and not by position.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

/// The detail's selection, kept by identity (the SSID), not by position: the list reorders as
/// signals change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Pick {
    #[default]
    None,
    Network(Vec<u8>),
    /// The password field, under its network.
    Password,
    /// `Log in…`, above `More…`.
    Login,
    More,
}
