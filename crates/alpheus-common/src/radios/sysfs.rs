//! The two checks the sysfs readers share: a plain directory entry name and a small number.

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
