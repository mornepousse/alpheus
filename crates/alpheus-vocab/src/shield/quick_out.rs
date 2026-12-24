//! `QuickOut`, what the open quick panel is told of the Shield.

use super::usb_device::UsbDevice;

/// What the open quick panel is told.
#[derive(Debug)]
#[must_use]
pub enum QuickOut {
    /// A read's result for the open detail.
    Listed(Result<Vec<UsbDevice>, ()>),
    /// An `allow` ended (`failed`: it did not): the panel's tag goes, and the list is read again after a success.
    AllowDone { id: u32, failed: bool },
    /// The panel's `allow` was refused at once: the tag goes, nothing is read again.
    AllowRefused(u32),
}
