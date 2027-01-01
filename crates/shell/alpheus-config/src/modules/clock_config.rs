//! `ClockConfig`, the `[clock]` section.

use serde::Deserialize;

/// Maximum number of world clocks in `[clock] zones`.
pub const MAX_ZONES: usize = 8;

/// Maximum number of local `.ics` files or folders in `[clock] calendars`.
pub const MAX_CALENDARS: usize = 8;

/// Maximum byte length of a single IANA zone name (the longest standard name is ~32 bytes).
const MAX_ZONE_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClockConfig {
    /// The time, in bold accent.
    pub format: String,
    /// The date, muted, before the time; empty = no date.
    pub date: String,
    /// A left click on the clock opens the calendar (default true:
    /// docs/features/calendar.md).
    pub calendar: bool,
    /// ISO week numbers in the calendar (default false).
    pub week_numbers: bool,
    /// Centre the clock on the bar independently of module order, on any style (default false).
    pub center: bool,
    /// World clocks shown under the calendar (`"America/New_York"` or `"NYC=America/New_York"`).
    pub zones: Vec<String>,
    /// Local `.ics` files or directories read when the calendar opens (`~/` allowed; no network).
    pub calendars: Vec<String>,
}

impl Default for ClockConfig {
    fn default() -> Self {
        ClockConfig {
            format: "%H:%M".into(),
            date: "%a %e %b".into(),
            calendar: true,
            week_numbers: false,
            center: false,
            zones: Vec::new(),
            calendars: Vec::new(),
        }
    }
}

/// Whether `name` is a safe relative IANA zone identifier (no leading `/`, no `..`, ASCII only).
pub fn is_valid_zone_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_ZONE_BYTES || name.starts_with('/') || name.ends_with('/') {
        return false;
    }
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+' | b'/' | b'.')) {
        return false;
    }
    name.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// Checks `[clock] zones`: at most `MAX_ZONES` entries, each `Zone` or `Label=Zone` with a safe
/// zone name and no control characters.
pub fn check_zones(zones: &[String]) -> Result<(), String> {
    if zones.len() > MAX_ZONES {
        return Err(format!("clock.zones: at most {MAX_ZONES} entries"));
    }
    for entry in zones {
        if entry.chars().any(char::is_control) {
            return Err("clock.zones: control character in entry".into());
        }
        let zone = match entry.split_once('=') {
            Some((label, z)) => {
                if label.trim().is_empty() {
                    return Err("clock.zones: empty label before =".into());
                }
                z
            }
            None => entry.as_str(),
        };
        if !is_valid_zone_name(zone) {
            return Err("clock.zones: invalid zone name".into());
        }
    }
    Ok(())
}

/// Checks `[clock] calendars`: at most `MAX_CALENDARS` paths, each absolute or starting with `~/`,
/// with no control characters.
pub fn check_calendars(paths: &[String]) -> Result<(), String> {
    if paths.len() > MAX_CALENDARS {
        return Err(format!("clock.calendars: at most {MAX_CALENDARS} entries"));
    }
    for path in paths {
        if path.trim().is_empty() {
            return Err("clock.calendars: empty path".into());
        }
        if path.chars().any(char::is_control) {
            return Err("clock.calendars: control character in path".into());
        }
        if !path.starts_with('/') && !path.starts_with("~/") {
            return Err("clock.calendars: path must be absolute or start with ~/".into());
        }
    }
    Ok(())
}
