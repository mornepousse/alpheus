//! `Listing`, what the Shield detail knows of the blocked devices.
//!
//! Never: run a command, read a clock or a file, put a device's name or id in a log line, or panic.
//! See: docs/features/shield.md

use alpheus_vocab::shield::usb_device::UsbDevice;

/// What the detail knows of the blocked devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    Reading,
    Devices(Vec<UsbDevice>),
    Failed,
    /// The mode is off: nothing is run, nothing listed.
    Off,
    /// The flag cannot be read: nothing is run, nothing listed, and the note does not say "off".
    Unknown,
}

impl Listing {
    /// What the detail says while nothing is listed: off, or unknown (never "off" on a guess).
    pub(super) fn idle(state: Option<bool>) -> Listing {
        if state.is_none() { Listing::Unknown } else { Listing::Off }
    }
}
