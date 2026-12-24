//! `ChipLine`, a row's fixed choices laid out and drawn as chips, and what a press on the panel hits.

use super::list_row::right_edge;
use super::{ON_ACCENT, SWITCH_CELLS, geometry, layout, strip, tools};
use crate::state::launcher::Launcher;
use crate::view::box_layout::BoxLayout;
use crate::view::click::Click;
use crate::view::render::ring_shape;
use crate::view::sheet::Sheet;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{Shape, ShapeKind};
use alpheus_bar::widgets::list::EIGHTHS;
use std::borrow::Cow;

/// The chips a row's line shows: each drawn chip's index, first column, width and text; whether
/// chips are cut off at the left and at the right.
struct ChipLine<'a> {
    chips: Vec<(usize, u16, u16, Cow<'a, str>)>,
    cut_left: bool,
    cut_right: bool,
}

/// The columns a row's chips take in the list pane `list`: from past its tile to before its switch
/// and its letter's capsule (a row with chips shows no `›`), as `item_row` lays them out.
pub(super) fn chip_columns(t: &Trail, list: (u16, u16)) -> (u16, u16) {
    let mut right = right_edge(t, list);
    if t.switch.is_some() {
        right = right.saturating_sub(SWITCH_CELLS);
    }
    (list.0 + 5, right.saturating_sub(1))
}

/// A row's fixed choices as chips within `columns`, one blank cell apart: the line starts at the
/// first chip, or as far right as the picked one needs to show; when they do not all fit, two
/// cells are kept at each cut end for its mark (at the left only once the line starts further right).
fn chip_layout<'a>((start, stop): (u16, u16), list: &'a [String], picked: Option<usize>) -> ChipLine<'a> {
    let room = stop.saturating_sub(start);
    // A chip never wider than the line, its cut marks kept; one that fits is borrowed.
    let most = room.saturating_sub(6);
    let words: Vec<Cow<'a, str>> =
        list.iter().map(|c| if text_width(c) <= most { Cow::Borrowed(c.as_str()) } else { Cow::Owned(truncate(c, most)) }).collect();
    let widths: Vec<u16> = words.iter().map(|w| text_width(w) + 2).collect();
    let span = |from: usize, to: usize| widths.get(from..=to).map_or(0, |w| w.iter().map(|w| w + 1).sum::<u16>().saturating_sub(1));
    let cut = span(0, widths.len().saturating_sub(1)) > room;
    let to = if cut { stop.saturating_sub(2) } else { stop };
    let anchor = picked.unwrap_or(0);
    let mut first = 0;
    while first < anchor && span(first, anchor) > to.saturating_sub(start + 2) {
        first += 1;
    }
    let mut x = if first > 0 { start + 2 } else { start };
    let mut chips = Vec::new();
    let n = words.len();
    for (i, (word, w)) in words.into_iter().zip(widths).enumerate().skip(first) {
        if x + w > to {
            break;
        }
        chips.push((i, x, w, word));
        x += w + 1;
    }
    let drawn = chips.last().map_or(first, |(i, ..)| i + 1);
    ChipLine { chips, cut_left: first > 0, cut_right: drawn < n }
}

/// A row's fixed choices as chips on row `y` within `columns` (`chip_layout`), the picked one
/// filled, `‹` and `›` at the cut ends, as on the tab strip.
pub(super) fn chip_line(
    g: &mut Grid,
    shapes: &mut Vec<Shape>,
    y: usize,
    (start, stop): (u16, u16),
    list: &[String],
    picked: Option<usize>,
) {
    let line = chip_layout((start, stop), list, picked);
    for (i, x, w, word) in &line.chips {
        let on = Some(*i) == picked;
        shapes.push(ring_shape(y, *x, *w, 1, ShapeKind::Chip(if on { Tint::AccentContainer } else { Tint::Pill })));
        g.write(x + 1, x + w - 1, word, if on { ON_ACCENT } else { Style::NORMAL });
    }
    if line.cut_left {
        g.write(start, start + 1, "‹", Style::MUTED);
    }
    if line.cut_right {
        g.write(stop.saturating_sub(1), stop, "›", Style::MUTED);
    }
}

/// Cell (column, row) of the panel → what it hits: a tab of the strip, a chip of a row, or an
/// item (its two lines are its result).
pub(in crate::view) fn hit(l: &Launcher, b: &BoxLayout, column: u16, row: u16, eighth: u8) -> Click {
    tools::sheet(l).map_or(Click::Inside, |s| hit_sheet(&s, b, column, row, eighth))
}

/// `hit` on the sheet `s`: the press at `eighth` of ring row `row` lands on the row the painter
/// drew there (`layout`'s nudges), so a click in a gap between tools, or in the half row a lift
/// leaves, hits nothing.
pub(super) fn hit_sheet(s: &Sheet, b: &BoxLayout, column: u16, row: u16, eighth: u8) -> Click {
    let g = geometry(b);
    let y8 = usize::from(row) * EIGHTHS as usize + usize::from(eighth);
    if let Some(tabs) = g.tabs
        && layout::covers(tabs, 1, layout::row_nudge(s.look, usize::from(b.rows), tabs), y8)
    {
        return strip(&s.tabs, s.open_tab.unwrap_or(0), b)
            .tabs
            .iter()
            .find(|(_, x, w, _)| (*x..x + w).contains(&column))
            .map_or(Click::Inside, |(i, ..)| Click::Tab(*i));
    }
    if !(g.list.0..g.list.1).contains(&column) {
        return Click::Inside;
    }
    let Some((found, SheetRow::Item(item))) =
        layout::list(s, &g).into_iter().find(|p| p.item && layout::covers(p.slot, p.cells, p.nudge, y8)).map(|p| (p, &s.rows[p.index]))
    else {
        return Click::Inside;
    };
    // The second line of a row with chips: the chip under the pointer, if any.
    if layout::covers(found.slot + 1, 1, found.nudge, y8)
        && let Some((chips, picked)) = item.trail.chips
        && let Some((k, ..)) =
            chip_layout(chip_columns(&item.trail, g.list), chips, picked).chips.iter().find(|(_, x, w, _)| (*x..x + w).contains(&column))
    {
        return Click::Chip(s.first + found.tool, *k);
    }
    Click::Result(s.first + found.tool)
}
