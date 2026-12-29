//! `OsdConfig`, the `[osd]` section, and its check.

use crate::bar::module_id::ModuleId;
use crate::notify::osd_kind::OsdKind;
use serde::Deserialize;
use std::path::PathBuf;

/// The bounds of `[osd]`.
pub const OSD_TIMEOUT_MIN: u32 = 600;
pub const OSD_TIMEOUT_MAX: u32 = 5000;
pub const OSD_WIDTH_MIN: u16 = 24;
pub const OSD_WIDTH_MAX: u16 = 60;
pub const OSD_MARGIN_MAX: u32 = 400;

/// `[osd]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OsdConfig {
    /// Milliseconds the pill stays after the last change.
    pub timeout_ms: u32,
    /// Cells of the pill's row.
    pub width: u16,
    /// Logical px between the pill and the output's bottom edge.
    pub margin: u32,
    /// A device name in `backlight_dir`; empty: the first one in sorted order.
    pub backlight: String,
    /// Where the backlight devices are listed. Read only, and only on `alpheus-launch --osd brightness`.
    pub backlight_dir: PathBuf,
    /// Which pills show, each once.
    pub kinds: Vec<OsdKind>,
}

impl Default for OsdConfig {
    fn default() -> Self {
        OsdConfig {
            timeout_ms: 1300,
            width: 32,
            margin: 48,
            backlight: String::new(),
            backlight_dir: PathBuf::from("/sys/class/backlight"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    }
}

/// A device name as sysfs lists it: no path, nothing hidden, short.
pub(crate) fn plain_device(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name != "."
        && name != ".."
        && !name.contains(['/', '\0'])
        && !name.chars().any(char::is_control)
}

pub(crate) fn check_osd(o: &OsdConfig, modules: &[ModuleId]) -> Result<(), String> {
    if !(OSD_TIMEOUT_MIN..=OSD_TIMEOUT_MAX).contains(&o.timeout_ms) {
        return Err(format!("osd.timeout_ms {} out of range {OSD_TIMEOUT_MIN} to {OSD_TIMEOUT_MAX} ms", o.timeout_ms));
    }
    if !(OSD_WIDTH_MIN..=OSD_WIDTH_MAX).contains(&o.width) {
        return Err(format!("osd.width {} out of range {OSD_WIDTH_MIN} to {OSD_WIDTH_MAX} cells", o.width));
    }
    if o.margin > OSD_MARGIN_MAX {
        return Err(format!("osd.margin {} out of range 0 to {OSD_MARGIN_MAX} px", o.margin));
    }
    if !o.backlight.is_empty() && !plain_device(&o.backlight) {
        return Err(format!("osd.backlight must be a device name (as listed in backlight_dir), not {:?}", o.backlight));
    }
    if !o.backlight_dir.is_absolute() {
        return Err("osd.backlight_dir must be an absolute path".into());
    }
    for (i, kind) in o.kinds.iter().enumerate() {
        if o.kinds[..i].contains(kind) {
            return Err(format!("osd.kinds: duplicate {:?}", kind.name()));
        }
    }
    // Do-not-disturb is the notification server's: without the module there is nothing to follow.
    if o.kinds.contains(&OsdKind::Dnd) && !modules.contains(&ModuleId::Notifications) {
        return Err("osd.kinds: \"dnd\" needs \"notifications\" in modules".into());
    }
    Ok(())
}
