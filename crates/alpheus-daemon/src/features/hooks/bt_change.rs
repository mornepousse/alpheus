//! `BtChange`, what changed on the Bluetooth side.

/// What changed about Bluetooth: the adapter, or one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtChange {
    On,
    Off,
    /// A device connected: its name.
    Connected(String),
    /// A device disconnected: its name.
    Disconnected(String),
}
