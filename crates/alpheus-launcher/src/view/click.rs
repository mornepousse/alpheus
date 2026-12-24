//! `Click`, what a pointer hits in the box.

use crate::matching::mode::Mode;
use crate::state::launcher::Launcher;
use crate::view::box_layout::{BoxLayout, list_pane};
use crate::view::{binds, panel};
use alpheus_paint::overlay::cells::cell_and_eighth_under_fitted;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Result(usize),
    Mode(Mode),
    /// A tab of the Super+X panel's strip: an index into `Panel::tabs`.
    Tab(usize),
    /// A chip of a result's row in the Super+X panel's search: the result, the chip.
    Chip(usize, usize),
    Inside,
}

/// Cell (column, row) inside the box, and the eighth of the row (`0..8`) the pointer is on → what
/// it hits; None: outside the box.
pub fn hit(l: &Launcher, b: &BoxLayout, column: u16, row: u16, eighth: u8) -> Option<Click> {
    if column >= b.columns || row >= b.rows {
        return None;
    }
    if l.mode == Mode::Tools && panel::tools::shown(l) {
        return Some(panel::chips::hit(l, b, column, row, eighth));
    }
    if l.mode == Mode::Tools && binds::shown(l) {
        return Some(binds::hit(l, b, column, row));
    }
    if panel::launcher::drawn(l) {
        return Some(panel::launcher::hit(l, b, column, row, eighth));
    }
    // A level below the panel's root: the card right of its rows is no row.
    let listed = panel::tools::level_card(l, b).map(|(_, end, _)| list_pane(b, end));
    let b = listed.as_ref().unwrap_or(b);
    if column >= 1 && column < b.pane_end() && row >= b.list_top && row < b.list_top + b.list_rows {
        let index = l.top + usize::from(row - b.list_top);
        return Some(if index < l.results.len() { Click::Result(index) } else { Click::Inside });
    }
    Some(Click::Inside)
}

/// The layout's cell (column, row), in `hit`'s coordinates (the layout's ring of one blank
/// cell included), under a pointer at `position` (logical px) on the box; None in the frame's
/// margin, where no cell is. The third value is the eighth of the cell's row (`0..8`) the pointer
/// is on, from the row's top in the frame as painted (`hit`'s `eighth`).
pub fn hit_cell(
    position: (f64, f64),
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &alpheus_paint::border::frame::Frame,
    layout: &BoxLayout,
    size: (u32, u32),
) -> Option<(u16, u16, u8)> {
    let cells = (layout.columns.saturating_sub(2), layout.rows.saturating_sub(2));
    cell_and_eighth_under_fitted(position.0, position.1, scale, advance_phys, row_height, frame, cells, size)
        .map(|(column, row, eighth)| (column + 1, row + 1, eighth))
}
