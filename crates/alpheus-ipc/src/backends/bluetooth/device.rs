//! `BtDevice`, a Bluetooth device as `bluetoothctl` lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtDevice {
    pub mac: String,
    pub name: String,
}
