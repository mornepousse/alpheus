//! The sysfs readers of the radios and the keyboard backlight, shared by the panel and the center.
//!
//! The quick panel (the daemon) and the control center share `rfkill` (the airplane switch) and `kbd_backlight` (the
//! keyboard's LEDs), and the two checks they share, a plain directory entry name and a sysfs number.
//!
//! Never:
//! - write, watch or run anything: each reader is a bounded read of a directory the caller names
//!   (`the_radio_readers_only_read`, `the_radio_readers_have_no_panicking_path`, in the daemon's
//!   tests/guardrails_radios.rs; `the_tray_spawns_no_thread`, in tests/guardrails.rs);
//! - trust sysfs: a name is plain, a number is a few digits, a directory is read up to
//!   `MAX_ENTRIES` entries.
//!
//! See: docs/features/quick-settings.md, docs/features/control-center.md.

pub mod kbd_backlight;
pub mod quick_argv;
pub mod rfkill;
pub mod sysfs;
pub mod wifi_qr;

#[cfg(test)]
mod tests;
