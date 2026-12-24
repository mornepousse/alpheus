//! `Show`, what the field shows.

use crate::password::tone::Tone;

/// What the field shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// One dot per character typed, at most FIELD_CELLS.
    Dots(u16),
    Message(&'static str, Tone),
    Empty,
}
