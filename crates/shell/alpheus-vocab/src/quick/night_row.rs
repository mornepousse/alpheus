//! `NightRow`, what the night light's quick settings row says.

use std::fmt;

/// What the night light's quick settings row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightRow {
    Auto,
    /// Held on until this minute of the day.
    OnUntil(u16),
    /// Held off until this minute of the day.
    OffUntil(u16),
    /// Another gamma client holds an output: alpheus does nothing.
    InUse,
}

impl fmt::Display for NightRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            NightRow::Auto => f.write_str("auto"),
            NightRow::InUse => f.write_str("in use"),
            NightRow::OnUntil(m) | NightRow::OffUntil(m) => write!(f, "{} until {:02}:{:02}", held(*self), m / 60, m % 60),
        }
    }
}

/// The word of a held state: `on` or `off`.
fn held(row: NightRow) -> &'static str {
    if matches!(row, NightRow::OnUntil(_)) { "on" } else { "off" }
}
