//! `Piece`, one run of text of a segment, in one style, with the zone it may have of its own.

use crate::layout::grid::Style;
use crate::layout::target::Target;

pub struct Piece {
    pub text: String,
    pub style: Style,
    pub target: Option<Target>,
}

pub(crate) fn piece(text: impl Into<String>, style: Style) -> Piece {
    Piece { text: text.into(), style, target: None }
}
