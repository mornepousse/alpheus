//! `BtView`, the panel's Bluetooth view: the adapter and the devices.

use crate::bluetooth::bt_adapter::BtAdapter;
use crate::bluetooth::bt_entry::BtEntry;

/// The panel's Bluetooth view: the first adapter (None: no BlueZ, or none), the paired devices in
/// path order, the ones nearby in the order the reader listed them (detail only).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BtView {
    pub adapter: Option<BtAdapter>,
    pub paired: Vec<BtEntry>,
    pub nearby: Vec<BtEntry>,
}
