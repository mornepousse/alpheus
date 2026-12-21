//! A boxed surface's content: rows of cells and the pixel shapes, lines and graphs around them.
//!
//! Never:
//! - draw: the painter (`paint::GridPaint::paint_boxed`) does, from this description;
//! - name a click's target: rows are `Grid<T>` of the caller's own target.
//!
//! See: docs/ARCHITECTURE.md ("The core").

mod edge;
mod graph;
mod series;
mod shape;
mod shape_kind;

use crate::grid::{CONT, Grid};
pub use alpheus_paint::overlay::EIGHTHS;
pub use edge::Edge;
pub use graph::Graph;
pub use series::Series;
pub use shape::Shape;
pub use shape_kind::ShapeKind;

/// A boxed surface's content: rows of cells, with the lines the painter draws in pixels between them
/// (`Painter::paint_boxed`). The frame itself (a 1 px stroke at the surface edge, rounded corners) and
/// the margin around the cells belong to the painter, not to the grid: a box-drawing glyph sits
/// in the middle of its cell, half a row from the edge at the top and bottom and half a column at
/// the sides, so a frame made of them never has even margins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boxed<T> {
    /// Every row as wide as the others (`columns()`).
    pub rows: Vec<Grid<T>>,
    /// Rows drawn as a 1 px horizontal line across the box (their cells stay blank).
    pub separators: Vec<usize>,
    /// A column drawn as a 1 px vertical line through the box (the launcher's preview divider).
    pub divider: Option<u16>,
    /// Graphs drawn in pixels over rectangles of cells (their cells stay blank).
    pub graphs: Vec<Graph>,
    /// Rounded shapes drawn in pixels under rectangles of cells, in order (a later one over an
    /// earlier one): the cells' text goes over them.
    pub shapes: Vec<Shape>,
    /// What the box's outermost content is, which the frame's margins are measured to.
    pub edge: Edge,
    /// Rows painted after the main ones, each at its slot (`rows` coordinates) and with its own
    /// nudge; their blank cells paint nothing. Empty on every surface but the Super+X panel.
    pub overlay: Vec<(usize, Grid<T>)>,
}

/// No row, nothing around: what every surface starts from (not derived: `T` needs no `Default`).
impl<T> Default for Boxed<T> {
    fn default() -> Self {
        Boxed {
            rows: Vec::new(),
            separators: Vec::new(),
            divider: None,
            graphs: Vec::new(),
            shapes: Vec::new(),
            edge: Edge::Text,
            overlay: Vec::new(),
        }
    }
}

impl<T> Boxed<T> {
    /// The size in cells, frame margin excluded.
    pub fn cells(&self) -> (u16, u16) {
        (self.rows.first().map_or(0, Grid::width), self.rows.len().min(usize::from(u16::MAX)) as u16)
    }
}

/// `rows` as the layouts build them: inside a ring of one blank cell all around (the row above and
/// below, the column left and right), which is where a frame of box-drawing glyphs would otherwise sit. The ring is
/// dropped; `separators` (row indexes) and `divider` (a column) are given in the ring's
/// coordinates and shift with it. Everything column- and row-based in the callers (hit-testing,
/// scrolling) keeps its numbers: it is the same offset of one cell, in a single place.
pub fn boxed<T>(rows: &[Grid<T>], separators: &[usize], divider: Option<u16>) -> Boxed<T> {
    let inner = rows.len().saturating_sub(2);
    let rows = rows.iter().skip(1).take(inner).map(Grid::without_edges).collect();
    Boxed {
        rows,
        separators: separators.iter().filter_map(|r| r.checked_sub(1)).filter(|r| *r < inner).collect(),
        divider: divider.and_then(|c| c.checked_sub(1)),
        graphs: Vec::new(),
        shapes: Vec::new(),
        edge: Edge::Text,
        overlay: Vec::new(),
    }
}

/// Content rows alone (the calendar, a tooltip): each as wide as the widest plus a blank cell on each
/// side (the pad every menu row carries, so the text keeps the same distance from the frame), a
/// narrower row padded with blanks, styles kept.
pub fn padded<T>(content: &[Grid<T>]) -> Boxed<T> {
    let inner = content.iter().map(Grid::width).max().unwrap_or(0);
    let columns = inner.saturating_add(2);
    let rows = content
        .iter()
        .map(|c| {
            let mut g = Grid::empty(columns);
            for (i, cell) in c.cells().iter().enumerate() {
                // Cell by cell, styles kept; a wide character's continuation comes with it.
                if cell.ch != CONT {
                    g.write(1 + i as u16, columns - 1, &cell.ch.to_string(), cell.style);
                }
            }
            g
        })
        .collect();
    Boxed { rows, separators: Vec::new(), divider: None, graphs: Vec::new(), shapes: Vec::new(), edge: Edge::Text, overlay: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Style;

    /// The tests need no target of their own.
    type Grid = crate::grid::Grid<()>;

    fn row_of(text: &str, columns: u16) -> Grid {
        let mut g = Grid::empty(columns);
        g.write(0, columns, text, Style::NORMAL);
        g
    }

    #[test]
    fn padded_pads_each_side_makes_rows_as_wide_as_the_widest_and_keeps_styles() {
        let mut a = Grid::empty(3);
        a.write(0, 3, "abc", Style::ACTIVE);
        let b = Grid::empty(2);
        let boxed = padded(&[a, b]);
        let text: Vec<String> = boxed.rows.iter().map(Grid::text).collect();
        assert_eq!(text, [" abc ", "     "]);
        assert_eq!(boxed.rows[0].styles(), ".AAA.", "styles kept, the pad cells plain");
        assert_eq!(boxed.cells(), (5, 2));
        assert!(boxed.separators.is_empty() && boxed.divider.is_none());
        assert_eq!(padded::<()>(&[]).cells(), (0, 0), "no rows, no cells");
        let mut wide = Grid::empty(4);
        wide.write(0, 4, "日本", Style::NORMAL);
        assert_eq!(padded(&[wide]).rows[0].text(), " 日本 ", "a wide character comes whole");
    }

    #[test]
    fn boxed_drops_the_ring_and_shifts_what_is_given_in_its_coordinates() {
        // Ring row, three content rows (the middle one a separator), ring row; ring column each side.
        let rows = ["      ", " ab c ", "      ", " de   ", "      "].map(|t| row_of(t, 6));
        let b = boxed(&rows, &[2, 0, 4], Some(3));
        assert_eq!(b.cells(), (4, 3), "the ring is gone: 2 columns and 2 rows less");
        assert_eq!(b.rows[0].text(), "ab c");
        assert_eq!(b.rows[2].text(), "de  ");
        assert_eq!(b.separators, [1], "row 2 of the ring is row 1 inside; the ring rows themselves are no separator");
        assert_eq!(b.divider, Some(2), "column 3 of the ring is column 2 inside");
        assert_eq!(boxed(&rows, &[], Some(0)).divider, None, "a divider on the ring has nothing to draw");
        assert_eq!(boxed::<()>(&[], &[], None).cells(), (0, 0), "nothing at all: nothing panics");
        assert_eq!(boxed(&rows[..1], &[], None).cells(), (0, 0));
    }
}
