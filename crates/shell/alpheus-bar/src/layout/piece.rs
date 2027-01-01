//! `Piece`, one run of a segment's text, in one style, with its own zone if it has one.

use crate::layout::grid::style::Style;
use crate::layout::target::Target;

pub struct Piece {
    pub text: String,
    pub style: Style,
    pub target: Option<Target>,
    /// Optional inline horizontal micro-bar `(percent, style)` painted across this piece's cells.
    pub gauge: Option<(u8, Style)>,
}

pub(crate) fn piece(text: impl Into<String>, style: Style) -> Piece {
    Piece { text: text.into(), style, target: None, gauge: None }
}

/// Blank cells carrying an inline horizontal micro-bar (`percent` in `0..=100`).
pub(crate) fn gauge_piece(cells: u16, percent: u8, style: Style) -> Piece {
    Piece { text: " ".repeat(usize::from(cells)), style: Style::NORMAL, target: None, gauge: Some((percent.min(100), style)) }
}
