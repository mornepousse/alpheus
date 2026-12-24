//! `Network`, one row of the Wi-Fi detail: an SSID at its strongest access point.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

use alpheus_sources::network::wifi::security::Security;

/// One row of the detail: an SSID at its strongest access point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: Vec<u8>,
    pub label: String,
    pub strength: u8,
    pub security: Security,
    /// The first saved profile's uuid for this SSID.
    pub saved: Option<String>,
    pub connected: bool,
}
