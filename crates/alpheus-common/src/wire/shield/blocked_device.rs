//! `BlockedDevice`, a device Shield blocks, as the `shield-devices` reply lists it.

/// A device Shield blocks, as USBGuard numbers it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedDevice {
    pub id: u32,
    /// `1234:abcd`: four lowercase hex digits, a colon, four more.
    pub vid_pid: String,
    pub name: String,
}
