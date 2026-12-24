//! `BtChange`, what a signal changes in the open Bluetooth panel.

/// What a Bluetooth panel signal asks to read again (`Signal::bt_change`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtChange {
    /// The adapter's `Powered` or `PowerState`.
    Adapter(String),
    /// A device's properties; `rssi_only`: nothing but its signal strength moved.
    Device { path: String, rssi_only: bool },
    /// A device object appeared (scanning found it, or it was paired).
    Added(String),
    /// A device object went.
    Removed(String),
}
