//! `Headset`, the default sink's Bluetooth device and the profile of each mode.

use crate::sound::headset_mode::HeadsetMode;

/// The default sink's bluez5 device and what `wpctl set-profile` takes to switch it: its device id,
/// what a person reads (`pipewire::LABEL_MAX` bytes at most), the active mode, and the profile index
/// of each mode (the highest-priority available one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Headset {
    pub device: u32,
    pub label: String,
    pub active: HeadsetMode,
    pub hifi: u32,
    pub mic: u32,
}
