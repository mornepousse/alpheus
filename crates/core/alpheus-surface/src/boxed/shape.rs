//! A rounded shape under a rectangle of cells, drawn in pixels before the cells.

use super::shape_kind::ShapeKind;
use crate::grid::tint::Tint;

/// A rounded shape under a rectangle of cells of a `Boxed` (in its own coordinates, after `boxed`
/// drops the ring: set it after calling `boxed`, as a `Graph`), drawn in pixels by the painter
/// before the cells. A cell on it whose background is `Tint::Bg` keeps the shape's fill.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub row: usize,
    pub col: u16,
    pub width: u16,
    pub rows: u16,
    pub kind: ShapeKind,
    /// A glyph the painter draws over the shape's fill, in its tint, centred in the shape's pixel
    /// rectangle on both axes (a tool's tile: the cell grid cannot place a glyph between two rows,
    /// nor cut a wide one into a narrower span): the first character, or the second when no loaded
    /// face draws the first.
    pub glyph: Option<(char, char, Tint)>,
    /// Eighths of a row (`EIGHTHS`) its top and bottom edges move down (negative: up); `(0, 0)`
    /// on every surface but the Super+X panel.
    pub nudge: (i16, i16),
}

/// As derived (every field must be listed below), except that a zero nudge is left out: the snapshots of every surface that never
/// nudges keep their text.
impl std::fmt::Debug for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Shape");
        d.field("row", &self.row).field("col", &self.col).field("width", &self.width).field("rows", &self.rows);
        d.field("kind", &self.kind).field("glyph", &self.glyph);
        if self.nudge != (0, 0) {
            d.field("nudge", &self.nudge);
        }
        d.finish()
    }
}
