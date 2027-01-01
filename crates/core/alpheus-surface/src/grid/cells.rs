//! `Grid`, the cells of one row, written only through `Grid::write`, with its zones and its blocks.

use crate::grid::cell::{CONT, Cell};
use crate::grid::gauge::Gauge;
use crate::grid::group::Group;
use crate::grid::style::Style;
use crate::grid::zone::Zone;
use alpheus_base::width::char_width;
use alpheus_base::width::{is_displayed_control, nfc_chars};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid<T> {
    cells: Vec<Cell>,
    zones: Vec<Zone<T>>,
    /// The bar's blocks, left to right; empty under `flat` (nothing paints them) and on every
    /// other surface.
    groups: Vec<Group>,
    /// Inline horizontal micro-bars painted over spans of blank cells; empty unless a module
    /// emits gauges (e.g. `[resources] display = "bars" | "auto"`).
    gauges: Vec<Gauge>,
    /// First column of the bar's right-hand side: where the free space ends (the grid's width
    /// when there is none).
    split: u16,
    /// `notch` or `[clock] center = true`: the clock's block was laid out centred on the bar,
    /// out of the order (`Grid::group` of kind `Clock` is then between the two sides).
    centred: bool,
    /// Eighths of a row (`list::EIGHTHS`) this row, in a `Boxed`, is drawn below its slot.
    nudge: i16,
}

impl<T> Grid<T> {
    pub fn empty(columns: u16) -> Grid<T> {
        Grid {
            cells: vec![Cell { ch: ' ', style: Style::NORMAL }; columns as usize],
            zones: Vec::new(),
            groups: Vec::new(),
            gauges: Vec::new(),
            split: columns,
            centred: false,
            nudge: 0,
        }
    }

    /// Draws the row `eighths` eighths of a row below its slot (negative: above).
    pub fn set_nudge(&mut self, eighths: i16) {
        self.nudge = eighths;
    }

    pub fn nudge(&self) -> i16 {
        self.nudge
    }

    pub fn width(&self) -> u16 {
        self.cells.len() as u16
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The grid without its first and last cell (nothing at all when narrower than 3 cells);
    /// zones are not kept.
    pub fn without_edges(&self) -> Grid<T> {
        let inner = self.cells.get(1..self.cells.len().saturating_sub(1)).unwrap_or(&[]);
        Grid {
            cells: inner.to_vec(),
            zones: Vec::new(),
            groups: Vec::new(),
            gauges: Vec::new(),
            split: inner.len() as u16,
            centred: false,
            nudge: self.nudge,
        }
    }

    pub fn zones(&self) -> &[Zone<T>] {
        &self.zones
    }

    /// Writes `text` at `col`, never past `end` (excluded) nor the grid;
    /// returns the next column. A wide character that no longer fits is not
    /// cut in half.
    pub fn write(&mut self, col: u16, end: u16, text: &str, style: Style) -> u16 {
        let end = end.min(self.width());
        let mut x = col;
        for c in nfc_chars(text) {
            let c = if is_displayed_control(c) { ' ' } else { c };
            let w = char_width(c);
            if w == 0 {
                continue;
            }
            if x.saturating_add(w) > end {
                break;
            }
            self.clear_wide_edge(x, w);
            self.cells[x as usize] = Cell { ch: c, style };
            if w == 2 {
                self.cells[x as usize + 1] = Cell { ch: CONT, style };
            }
            x += w;
        }
        x
    }

    /// Before writing a cell of width `w` at `x`, clears half of an existing
    /// wide character that would become orphaned: if `x` is the continuation
    /// (`CONT`) of a wide character, its start at `x - 1`; if the cell right
    /// after the write (`x + w`) is a continuation, its start was just
    /// overwritten: that continuation.
    fn clear_wide_edge(&mut self, x: u16, w: u16) {
        let i = x as usize;
        let empty = Cell { ch: ' ', style: Style::NORMAL };
        if i > 0 && self.cells[i].ch == CONT {
            self.cells[i - 1] = empty;
        }
        let after = i + w as usize;
        if after < self.cells.len() && self.cells[after].ch == CONT {
            self.cells[after] = empty;
        }
    }

    pub fn zone(&mut self, start: u16, end: u16, target: T) {
        if start < end {
            self.zones.push(Zone { start, end, target });
        }
    }

    /// Records a block, cut to the grid; an empty one (`start >= end` once cut) is not kept. The
    /// blocks stay ordered by their first cell, whichever order they are recorded in.
    pub fn group(&mut self, g: Group) {
        let end = g.end.min(self.width());
        if g.start < end {
            let at = self.groups.partition_point(|b| b.start <= g.start);
            self.groups.insert(at, Group { end, ..g });
        }
    }

    /// Whether the clock's block sits centred, out of the order (`notch`).
    pub fn centred(&self) -> bool {
        self.centred
    }

    pub fn set_centred(&mut self) {
        self.centred = true;
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// Records an inline micro-bar, cut to the grid; empty spans are dropped.
    pub fn gauge(&mut self, g: Gauge) {
        let end = g.end.min(self.width());
        if g.start < end {
            self.gauges.push(Gauge { end, percent: g.percent.min(100), ..g });
        }
    }

    pub fn gauges(&self) -> &[Gauge] {
        &self.gauges
    }

    pub fn split(&self) -> u16 {
        self.split
    }

    pub fn set_split(&mut self, col: u16) {
        self.split = col.min(self.width());
    }

    pub fn target_at(&self, col: u16) -> Option<&T> {
        self.zone_at(col).map(|z| &z.target)
    }

    /// The zone under `col` (its target and cells: the menu popup's anchor).
    pub fn zone_at(&self, col: u16) -> Option<&Zone<T>> {
        self.zones.iter().find(|z| (z.start..z.end).contains(&col))
    }

    /// Text of the grid (snapshots), continuations of wide characters omitted.
    pub fn text(&self) -> String {
        self.cells.iter().filter(|c| c.ch != CONT).map(|c| c.ch).collect()
    }

    /// One style code per cell (see `Style::code`).
    pub fn styles(&self) -> String {
        self.cells.iter().map(|c| c.style.code()).collect()
    }
}
