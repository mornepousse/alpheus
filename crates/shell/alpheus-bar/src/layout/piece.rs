//! `Piece`, one run of a segment's text, in one style, with its own zone if it has one.

use crate::layout::grid::style::Style;
use crate::layout::target::Target;

pub struct Piece {
    pub text: String,
    pub style: Style,
    pub target: Option<Target>,
}

pub(crate) fn piece(text: impl Into<String>, style: Style) -> Piece {
    Piece { text: text.into(), style, target: None }
}
