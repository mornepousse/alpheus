//! The keyboard backlight of the control center's Home tab: the LED read, a level set.
//!
//! The LED is read from sysfs, a level is set with `brightnessctl --class=leds`.
//!
//! The read is `radios::kbd_backlight::find` (the panel's own), the command is
//! `quick_argv::kbd_argv` (the panel's own); `[quick] kbd_backlight = false` hides the row and the
//! LED is then never read.
//!
//! Never:
//! - write sysfs: `brightnessctl` is the interface;
//! - take a level from anywhere but the LED's own range: the caller passes one it stepped over
//!   `Kbd::stepped`;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/features/quick-settings.md (the keyboard backlight row).

pub mod sys;

use alpheus_common::backends::result::BResult;
use alpheus_common::radios::kbd_backlight::Kbd;

pub trait KbdBacklight: Send + Sync {
    /// The backlight, or None when there is none (no LED, or `[quick] kbd_backlight = false`).
    fn read(&self) -> BResult<Option<Kbd>>;
    /// Sets `device`'s own level (0 allowed).
    fn set(&self, device: &str, level: u8) -> BResult<()>;
}
