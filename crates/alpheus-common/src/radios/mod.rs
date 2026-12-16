//! The sysfs readers of the radios and the keyboard backlight, shared by the quick panel (the
//! daemon) and the control center: `rfkill` (the airplane switch) and `kbd_backlight` (the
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
pub mod rfkill;

/// Entries of a sysfs directory looked at, at most (a laptop lists one or two).
pub const MAX_ENTRIES: usize = 64;

/// The longest sysfs number read (a u32 has 10 digits).
pub const LEVEL_DIGITS: usize = 10;

/// A device name as sysfs lists it: no path, nothing hidden.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0']) && !name.chars().any(char::is_control)
}

/// A sysfs number: trimmed, 1 to `LEVEL_DIGITS` ASCII digits, no sign. (Ten digits can still be
/// larger than a `u32`; that gives None too.)
pub fn parse_level(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() || t.len() > LEVEL_DIGITS || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_plain_or_not() {
        for ok in ["panel", "rfkill0", "input3::kbd_backlight"] {
            assert!(plain(ok), "{ok:?}");
        }
        for bad in ["", ".", "..", "a/b", "../x", "a\0b", "a\nb"] {
            assert!(!plain(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_level_is_a_small_integer_or_nothing() {
        assert_eq!(parse_level("19393\n"), Some(19393));
        assert_eq!(parse_level(" 7 "), Some(7));
        assert_eq!(parse_level("4294967295"), Some(u32::MAX));
        for bad in ["", "\n", "-1", "+5", "12a", "1 2", "4294967296", "12345678901", "１２"] {
            assert_eq!(parse_level(bad), None, "{bad:?}");
        }
    }
}
