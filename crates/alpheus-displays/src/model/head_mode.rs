//! `HeadMode`, one mode of a head: its size and its rate in millihertz.

use alpheus_common::displays::mode::Mode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadMode {
    pub width: i32,
    pub height: i32,
    pub mhz: i32,
    pub preferred: bool,
}

/// Millihertz to whole Hz, rounded.
pub fn hz(mhz: i32) -> u32 {
    ((i64::from(mhz) + 500) / 1000).clamp(0, i64::from(u32::MAX)) as u32
}

/// Whether a mode has a usable size; negative sizes (garbage from the
/// compositor) are ignored everywhere.
pub(super) fn sane(m: &HeadMode) -> bool {
    m.width > 0 && m.height > 0
}

pub(super) fn to_mode(m: &HeadMode) -> Mode {
    Mode { width: m.width.max(0) as u32, height: m.height.max(0) as u32, refresh: hz(m.mhz) }
}
