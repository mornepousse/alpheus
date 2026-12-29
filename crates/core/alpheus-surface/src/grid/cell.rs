//! `Cell`, one character of a grid and its style.

use crate::grid::style::Style;

/// Second cell of a wide character: nothing to draw.
pub const CONT: char = '\0';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub style: Style,
}
