//! The pane's page: its height in eighths and the rows that fit.

use crate::tools::panel::line::Line;
use crate::tools::panel::panel_row::PanelRow;
use crate::tools::panel::slot::Slot;

/// One row is this many eighths: the unit the panel's list is measured in.
const ROW: usize = alpheus_bar::widgets::list::EIGHTHS as usize;
/// Eighths of a row the panel lifts its rows from the blank row under the search field down to the
/// footer's line: the gap field to tabs is half a row, not a whole one.
pub const HEAD_LIFT: usize = 4;
/// Eighths of a row between a two-line tool and the two-line tool, or the section label, right
/// under it.
pub const ITEM_GAP: usize = 3;

/// The list pane's capacity in eighths of a row: its `pane_rows` lines, and for the panel the
/// half row its lift gives back.
pub const fn pane_eighths(pane_rows: usize, look_panel: bool) -> usize {
    pane_rows * ROW + if look_panel { HEAD_LIFT } else { 0 }
}

/// The panel's page for a pane of `pane_rows` lines: its capacity in eighths of a row and the
/// eighths between a two-line tool and what follows it. The one place the view, the model's page
/// and the letters read them from.
pub const fn panel_page(pane_rows: usize) -> (usize, usize) {
    (pane_eighths(pane_rows, true), ITEM_GAP)
}

/// The list's rows, then the first eighth shown: tool `top` (with its label right above it), moved
/// down only as far as tool `selected` needs to show whole. Shared by the view and the letters, so
/// a letter reaches exactly the tools drawn. `capacity` is in eighths of a row, `gap` the eighths
/// between consecutive two-line tools.
pub fn window(rows: &[PanelRow], top: usize, selected: Option<usize>, capacity: usize, gap: usize) -> (Vec<Line>, usize) {
    let kinds = rows.iter().map(|r| match r {
        PanelRow::Tool(_) => (true, 2),
        PanelRow::Section(_) => (false, 1),
    });
    let (slots, start) = window_of(kinds, top, selected, capacity, gap);
    let lines = rows.iter().zip(slots).map(|(&row, s)| Line { at: s.at, height: s.height, row, tool: s.tool }).collect();
    (lines, start)
}

/// `window` over rows known only as label (`false`) or item (`true`), and the lines each takes: a
/// two-line item right after a two-line item sits `gap` eighths lower, and so does a label right
/// after one; one-line rows never do. A label at the window's top has its gap above the first
/// eighth shown: it shows none.
pub fn window_of(
    rows: impl Iterator<Item = (bool, usize)>,
    top: usize,
    selected: Option<usize>,
    capacity: usize,
    gap: usize,
) -> (Vec<Slot>, usize) {
    let mut lines = Vec::with_capacity(rows.size_hint().0);
    let (mut at, mut tool, mut after_tall) = (0, 0, false);
    for (item, height) in rows {
        let tall = item && height == 2;
        at += if (tall || !item) && after_tall { gap } else { 0 };
        lines.push(Slot { at, item, height: height * ROW, tool });
        at += height * ROW;
        tool += usize::from(item);
        after_tall = tall;
    }
    let total = at;
    // The first line of tool `k`, its label's when the label is right above it.
    let begin = |k: usize| {
        let Some(i) = lines.iter().position(|x| x.item && x.tool == k) else { return 0 };
        let above = i.checked_sub(1).and_then(|p| lines.get(p)).filter(|x| !x.item);
        above.or_else(|| lines.get(i)).map_or(0, |x| x.at)
    };
    let mut start = begin(top);
    if let Some(selected) = selected {
        let first = begin(selected);
        let end = lines.iter().find(|x| x.item && x.tool == selected).map_or(0, |x| x.at + x.height);
        if end > start + capacity {
            start = end - capacity;
        }
        start = start.min(first);
    }
    (lines, start.min(total.saturating_sub(capacity)))
}
