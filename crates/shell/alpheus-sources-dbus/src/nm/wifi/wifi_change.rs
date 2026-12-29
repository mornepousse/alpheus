//! `WifiChange`, what a signal changes in the open Wi-Fi panel.

/// What a detail signal asks to read again (`Signal::wifi_change`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiChange {
    /// One access point's properties.
    AccessPoint(String),
    /// The device's list of access points (AccessPointAdded, AccessPointRemoved).
    AccessPoints,
    /// The saved connections (NewConnection, ConnectionRemoved).
    Saved,
}
