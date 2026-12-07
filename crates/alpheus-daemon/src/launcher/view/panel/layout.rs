//! Where the rows of a sheet's list lie, in eighths of a row: `render_sheet` draws them there and
//! `hit_sheet` answers a click from the same places, so a click lands on the row drawn under it.
//!
//! See: docs/features/tools-menu.md ("The command panel").

use super::Geometry;
use crate::launcher::tools::panel::{HEAD_LIFT, ITEM_GAP, pane_eighths, window_of};
use crate::launcher::view::sheet::{Look, Sheet, SheetRow};
use crate::list::EIGHTHS;

impl Look {
    /// The eighths of a row the rows from the blank row under the field down to the footer's line
    /// move up.
    pub(super) fn lift(self) -> i16 {
        match self {
            Look::Classic => 0,
            Look::Panel => HEAD_LIFT as i16,
        }
    }

    /// The eighths between a two-line row and the two-line row right under it.
    pub(super) fn gap(self) -> usize {
        match self {
            Look::Classic => 0,
            Look::Panel => ITEM_GAP,
        }
    }

    /// The list pane's capacity, in eighths of a row.
    pub(super) fn capacity(self, pane_rows: usize) -> usize {
        pane_eighths(pane_rows, self == Look::Panel)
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
