//! `BtState`, what BlueZ says of Bluetooth, for the bar.

use crate::bluetooth::bt_device::BtDevice;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtState {
    /// No bluetoothd, or no adapter: hidden.
    Absent,
    /// Adapter powered off: hidden.
    Off,
    /// Connected devices: those reporting a battery first, then by name.
    On { devices: Vec<BtDevice> },
}
