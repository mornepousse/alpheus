//! `Battery`, the laptop's battery as UPower reads it, and the full battery's glyph.

use super::charge::Charge;

/// The `md-battery` glyph: a full battery, the chip's "down" glyph and the quick panel's row.
pub const BATTERY_FULL: char = '\u{f0079}'; // md-battery

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charge: Charge,
}
