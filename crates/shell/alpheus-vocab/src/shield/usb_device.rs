//! `UsbDevice`, one device USBGuard blocked.

/// One blocked device: USBGuard's id for it, its `vid:pid` and its cleaned name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDevice {
    pub id: u32,
    pub vid_pid: String,
    pub name: String,
}
