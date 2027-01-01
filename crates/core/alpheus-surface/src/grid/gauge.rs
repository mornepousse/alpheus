//! `Gauge`, an inline horizontal micro-bar painted across a span of blank cells.

use crate::grid::style::Style;

/// An inline horizontal micro-bar spanning `[start, end)` columns, filled to `percent` (0..=100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauge {
    pub start: u16,
    pub end: u16,
    /// Fill ratio in `0..=100`.
    pub percent: u8,
    /// Style whose foreground tint colours the filled portion (`Style::MUTED`, a module hue,
    /// `Style::WARN`, or `Style::ERROR`).
    pub style: Style,
}
