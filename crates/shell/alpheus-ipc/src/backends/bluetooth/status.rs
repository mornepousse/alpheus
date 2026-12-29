//! `BtStatus`, the adapter's power and the devices connected to it.

use crate::backends::bluetooth::device::BtDevice;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtStatus {
    pub powered: bool,
    pub connected: Vec<BtDevice>,
}
