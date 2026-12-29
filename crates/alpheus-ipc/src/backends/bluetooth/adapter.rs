//! `Bluetooth`, the adapter and its devices as the control center reads and drives them.

use crate::backends::bluetooth::device::BtDevice;
use crate::backends::bluetooth::status::BtStatus;
use alpheus_common::backends::result::BResult;

pub trait Bluetooth: Send + Sync {
    fn status(&self) -> BResult<BtStatus>;
    fn set_power(&self, on: bool) -> BResult<()>;
    /// The paired devices by name, at most `MAX_PAIRED`; one whose address is not six hex pairs is
    /// left out (it could not be connected to).
    fn paired(&self) -> BResult<Vec<BtDevice>>;
    /// `bluetoothctl connect|disconnect <mac>`; a `mac` that is not six hex pairs runs nothing.
    fn set_connected(&self, mac: &str, on: bool) -> BResult<()>;
}
