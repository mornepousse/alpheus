//! `KbdReread`, a re-read of the LED the panel shows.

use super::read;
use crate::radios::sysfs::plain;
use std::path::Path;

/// A re-read of the LED the panel shows (150 ms after its command).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KbdReread {
    Level(u8),
    /// The LED is there but its files did not read as a level this time: the last level stands.
    Unreadable,
    /// The LED's directory went: its row with it.
    Gone,
}

/// Re-reads `device` (a name `find` gave) under `dir`.
pub fn reread(dir: &Path, device: &str) -> KbdReread {
    if !plain(device) || !dir.join(device).is_dir() {
        return KbdReread::Gone;
    }
    match read(dir, device) {
        Some(k) => KbdReread::Level(k.level),
        None => KbdReread::Unreadable,
    }
}
