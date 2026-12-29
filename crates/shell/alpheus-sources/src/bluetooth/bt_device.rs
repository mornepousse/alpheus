//! `BtDevice`, a connected device as the bar shows it: its name and its battery.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtDevice {
    pub name: String,
    pub battery: Option<u8>,
}
