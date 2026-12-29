//! Where the rows of a sheet's list lie, in eighths of a row.
//!
//! `render_sheet` draws them there and
//! `hit_sheet` answers a click from the same places, so a click lands on the row drawn under it.
//!
//! See: docs/features/tools-menu.md ("The command panel").

use super::Geometry;
use crate::tools::panel::page::{HEAD_LIFT, pane_eighths, panel_page, window_of};
use crate::view::sheet::Sheet;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use alpheus_bar::widgets::list::EIGHTHS;

impl Look {
    /// The eighths of a row the rows from the blank row under the field down to the footer's line
    /// move up.
    pub(super) fn lift(self) -> i16 {
        match self {
            Look::Classic => 0,
            Look::Panel => HEAD_LIFT as i16,
        }
    }

    /// The columns between the list pane's first column and what the list draws: the panel's
    /// list starts at the common margin column, the launcher's one cell in.
    pub(super) fn inset(self) -> u16 {
        match self {
            Look::Classic => 1,
            Look::Panel => 0,
        }
    }

    /// The cells a tile is wide: the panel's is square, the launcher's narrower.
    pub(super) fn tile_columns(self) -> u16 {
        match self {
            Look::Classic => 3,
            Look::Panel => 4,
        }
    }

    /// The eighths between a two-line row and the two-line row right under it.
    pub(super) fn gap(self) -> usize {
        match self {
            Look::Classic => 0,
            Look::Panel => panel_page(0).1,
        }
    }

    /// The list pane's capacity, in eighths of a row.
    pub(super) fn capacity(self, pane_rows: usize) -> usize {
        match self {
            Look::Classic => pane_eighths(pane_rows, false),
            Look::Panel => panel_page(pane_rows).0,
        }
    }
}

/// A row of the list as drawn, whole: which row of the sheet, the grid row it starts on and how
/// far down that row is nudged (eighths of a row, the lift included).
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    /// An index into `Sheet::rows`.
    pub(super) index: usize,
    /// The ring's row its first line is written on.
    pub(super) slot: usize,
    pub(super) nudge: i16,
    /// The grid rows it takes: a label's one, an item's one or two.
    pub(super) cells: usize,
    /// The item's index among the items; a label's, the next item's.
    pub(super) tool: usize,
    pub(super) item: bool,
}

/// The ring's rows the lift moves: from the blank row under the field down to the footer's line
/// (excluded), which stays with the footer.
pub(super) fn lifted(rows: usize) -> std::ops::Range<usize> {
    2..rows.saturating_sub(3)
}

/// The nudge of the sheet's ring row `slot` before the list places anything on it: the lift's,
/// for a row of the lifted range (`render_sheet` sets it, `hit_sheet` reads it back).
pub(super) fn row_nudge(look: Look, rows: usize, slot: usize) -> i16 {
    if lifted(rows).contains(&slot) { -look.lift() } else { 0 }
}

/// Whether a row of `cells` grid rows starting at ring row `slot`, drawn `nudge` eighths lower,
/// covers eighth `y8` of the box (ring rows from its first row's top): what the painter draws is
/// what a press on it lands on.
pub(super) fn covers(slot: usize, cells: usize, nudge: i16, y8: usize) -> bool {
    let top = (slot * EIGHTHS as usize) as i64 + i64::from(nudge);
    (top..top + (cells * EIGHTHS as usize) as i64).contains(&(y8 as i64))
}

/// The rows of `s`'s list that show whole in its pane, top to bottom. Only what shows whole: an
/// item cut by the pane's edge is left out, and a label with it (a label always has an item under
/// it: an empty section is not listed).
pub(super) fn list(s: &Sheet, g: &Geometry) -> Vec<Placed> {
    let capacity = s.look.capacity(g.pane_rows);
    let kinds = s.rows.iter().map(|r| (matches!(r, SheetRow::Item(_)), r.lines()));
    let (slots, start) = window_of(kinds, s.top, s.follow, capacity, s.look.gap());
    let mut out = Vec::with_capacity(slots.len());
    for (i, slot) in slots.iter().enumerate() {
        let Some(top) = slot.at.checked_sub(start) else { continue };
        let height = if slot.item { slot.height } else { slot.height + slots.get(i + 1).map_or(2 * EIGHTHS as usize, |next| next.height) };
        if top + height > capacity {
            break;
        }
        let eighths = EIGHTHS as usize;
        out.push(Placed {
            index: i,
            slot: g.pane_top + top / eighths,
            nudge: (top % eighths) as i16 - s.look.lift(),
            cells: slot.height / eighths,
            tool: slot.tool,
            item: slot.item,
        });
    }
    out
}
