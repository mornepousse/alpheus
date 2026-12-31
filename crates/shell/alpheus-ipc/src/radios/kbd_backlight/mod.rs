//! The keyboard's backlight, read from sysfs: the first LED's brightness and its maximum.
//!
//! It is read when the quick panel opens (or 150 ms after its keyboard
//! backlight command) and when the control center's Home tab is shown: the first
//! `<kbd_backlight_dir>/*::kbd_backlight` LED in sorted order, its
//! `brightness` and `max_brightness`, each a small number. Read only and capped (`read_capped`);
//! never watched, never written: `brightnessctl --class=leds` changes it (`quick_argv::kbd_argv`).
//! The level is the device's own (three on a ThinkPad: off, low, high), shown as a
//! percentage of its maximum.
//!
//! Never:
//! - write a level, watch the device or run a command (`the_tray_spawns_no_thread` has this file on
//!   its `NO_THREAD_NOR_COMMAND` list, `the_radio_readers_only_read` lists it);
//! - take another LED for the backlight (a capslock or micmute LED), or a device whose maximum is 0
//!   or above `MAX_LEVEL`;
//! - panic on what sysfs says (clippy denies `unwrap`, `expect` and `panic!`, see the crate's
//!   `lib.rs`).
//!
//! See: docs/features/quick-settings.md (the keyboard backlight row), docs/features/control-center.md,
//! docs/configuration.md (`[quick] kbd_backlight`, `kbd_backlight_dir`). Callers: the daemon's quick
//! panel (`quick/app/mod.rs`) and the control center.

pub mod reread;

use super::sysfs::{MAX_ENTRIES, parse_level, plain};
use alpheus_common::theme::settings::read_capped;
use std::path::Path;

/// What a keyboard backlight's LED name ends with (`tpacpi::kbd_backlight`, `asus::kbd_backlight`).
pub const SUFFIX: &str = "::kbd_backlight";
/// The largest maximum taken: a larger `max_brightness` hides the row (a level must fit a `u8`, and
/// no keyboard has that many).
pub const MAX_LEVEL: u8 = 255;

/// The keyboard backlight as the panel shows it: its LED (`brightnessctl --device=`), its level and
/// its maximum (1 to `MAX_LEVEL`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kbd {
    pub device: String,
    pub level: u8,
    pub max: u8,
}

impl Kbd {
    /// The level as a percentage of the maximum, rounded; 0 with a zero maximum.
    pub fn percent(&self) -> u8 {
        if self.max == 0 {
            return 0;
        }
        let (l, m) = (u32::from(self.level.min(self.max)), u32::from(self.max));
        ((l * 100 + m / 2) / m) as u8
    }

    /// One step up or down: one level when the maximum is at most 10, else `step_pct` percent of the
    /// maximum (rounded, at least one level); clamped to `0..=max`.
    pub fn stepped(&self, up: bool, step_pct: u8) -> u8 {
        step(self.level, self.max, up, step_pct)
    }

    /// The level nearest to `percent` of the maximum (a press on the bar), never above it.
    pub fn nearest(&self, percent: u8) -> u8 {
        let (p, m) = (u32::from(percent.min(100)), u32::from(self.max));
        ((p * m + 50) / 100) as u8
    }

    /// The next level, the maximum wrapping to 0 (Space and Enter).
    pub fn cycled(&self) -> u8 {
        if self.level >= self.max { 0 } else { self.level + 1 }
    }
}

/// `Kbd::stepped` from `level` of `max`, without a `Kbd` (the wheel folds it once per notch).
pub fn step(level: u8, max: u8, up: bool, step_pct: u8) -> u8 {
    let m = u32::from(max);
    let step = if max <= 10 { 1 } else { ((m * u32::from(step_pct) + 50) / 100).max(1) };
    let from = u32::from(level.min(max));
    let to = if up { (from + step).min(m) } else { from.saturating_sub(step) };
    to as u8
}

/// `device` under `dir` read as a level and a maximum; None when it is not there, a file is not a
/// small number, or the maximum is 0 or above `MAX_LEVEL`. A level above the maximum is the maximum.
fn read(dir: &Path, device: &str) -> Option<Kbd> {
    let d = dir.join(device);
    if !plain(device) || !d.is_dir() {
        return None;
    }
    let max = parse_level(&read_capped(&d.join("max_brightness")).ok()?)?;
    let max = u8::try_from(max).ok().filter(|m| *m >= 1)?;
    let level = parse_level(&read_capped(&d.join("brightness")).ok()?)?.min(u32::from(max)) as u8;
    Some(Kbd { device: device.to_string(), level, max })
}

/// The keyboard backlight: the first LED in sorted order whose name ends with `SUFFIX` and that
/// reads as a level; None hides the row. At most `MAX_ENTRIES` keyboard LEDs are kept, however
/// many other LEDs `read_dir` lists before them.
pub fn find(dir: &Path) -> Option<Kbd> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| plain(n) && n.ends_with(SUFFIX))
        .take(MAX_ENTRIES)
        .collect();
    names.sort();
    names.iter().find_map(|n| read(dir, n))
}
