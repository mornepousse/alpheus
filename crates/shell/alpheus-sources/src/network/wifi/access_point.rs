//! `AccessPoint`, a visible access point as the panel uses it.

use crate::network::wifi::security::Security;

/// A visible access point as the panel uses it (its hardware address is never kept).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPoint {
    /// 1 to 32 bytes, as broadcast: not always UTF-8.
    pub ssid: Vec<u8>,
    /// Percent.
    pub strength: u8,
    pub security: Security,
}
