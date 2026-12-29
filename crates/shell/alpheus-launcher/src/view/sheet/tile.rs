//! `Tile`, the coloured square behind a row's glyph.

use alpheus_bar::layout::grid::tint::Tint;

/// A glyph on a tile (`Look::tile_columns` wide, 2 rows): the one it asks for, the one drawn when
/// no loaded face has it, and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub glyph: char,
    pub fallback: char,
    pub tint: Tint,
}
