//! `Profile`, the connected network's profile, without its password.

use super::key_mgmt::KeyMgmt;

/// The connected network's profile, without its password.
pub struct Profile {
    pub ssid: String,
    pub hidden: bool,
    pub kind: KeyMgmt,
    /// Which of a WEP network's four keys it transmits with (`wep-tx-keyidx`); 0 for the others.
    pub wep_key: u8,
}
