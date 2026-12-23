//! `Backlight`, the screen's backlight as the panel shows it.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

/// The backlight as the panel shows it: its device (`brightnessctl --device=`) and level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    pub device: String,
    pub percent: u8,
}
