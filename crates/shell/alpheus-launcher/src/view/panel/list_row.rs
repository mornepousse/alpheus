//! The list pane's rows: a section label and an item on two lines, tile, name, trail.

use super::chips::{chip_columns, chip_line};
use super::{LETTER_CELLS, SWITCH_CELLS};
use crate::view::hints::capsule;
use crate::view::render::ring_shape;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::truncate::{truncate, truncate_middle};
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{Shape, ShapeKind};

/// A section label from the list pane's first column `list.0`: dim capitals, after `dot`'s hue's
/// dot when there is one.
pub(super) fn draw_label(dot: Option<Tint>, text: &str, list: (u16, u16), g: &mut Grid) {
    let mut x = list.0;
    if let Some(fg) = dot {
        x = g.write(x, list.1, "●", Style { fg, bg: Tint::Bg, bold: false }) + 1;
    }
    g.write(x, list.1, &truncate(text, list.1.saturating_sub(x + 1)), Style::MUTED);
}

/// An item on rows `y` and `y + 1` (`y` alone without a description: no tile, its name from the
/// tile's column): its tile (`push_tile`), its name (the matched characters in
/// the accent), its description dim below, or its fixed choices as chips, the picked one filled;
/// at the right of the first line its letter's capsule, its switch (the slot kept from the first
/// frame for an item with a state), `›` when it opens a level.
pub(super) fn item_row(
    item: &Item,
    selected: bool,
    y: usize,
    (list, look): ((u16, u16), Look),
    grid: &mut [Grid],
    shapes: &mut Vec<Shape>,
) {
    let lines = item.lines();
    if selected {
        // Under the tile and the capsule, listed before them.
        shapes.push(ring_shape(y, list.0, list.1.saturating_sub(list.0), u16::try_from(lines).unwrap_or(1), ShapeKind::Band));
    }
    let tile = list.0 + look.inset();
    if let Some(t) = item.tile.as_ref().filter(|_| lines == 2) {
        push_tile(t, y, tile, look.tile_columns(), shapes);
    }
    // From the right: the letter's capsule (its cells kept whether it shows), the switch, `›`.
    let t = &item.trail;
    let mut right = right_edge(t, list);
    if let Some(c) = t.letter {
        capsule(&mut grid[y], shapes, y, right, right + LETTER_CELLS, &c.to_string(), ShapeKind::Chip(Tint::Pill));
    }
    if let Some(state) = t.switch {
        right = right.saturating_sub(SWITCH_CELLS);
        if let Some(on) = state {
            shapes.push(ring_shape(y, right, 2, 1, ShapeKind::Switch(on)));
        }
    }
    if t.chevron {
        right = right.saturating_sub(2);
        grid[y].write(right, right + 1, "›", Style::MUTED);
    }
    if let Some(note) = &t.note {
        let note = truncate(note, right.saturating_sub(tile) / 3);
        let from = right.saturating_sub(text_width(&note));
        grid[y].write(from, right, &note, Style::MUTED);
        right = from.saturating_sub(1);
    }
    let (x, stop) = (if lines == 2 { list.0 + 5 } else { tile + 1 }, right.saturating_sub(1));
    let room = stop.saturating_sub(x);
    if item.marks.is_empty() {
        grid[y].write(x, stop, &truncate(&item.name, room), item.name_style);
    } else {
        marked(&mut grid[y], x, stop, &item.name, item.marks);
    }
    if let Some((chips, picked)) = t.chips {
        chip_line(&mut grid[y + 1], shapes, y + 1, chip_columns(t, list), chips, picked);
        return;
    }
    if let Some(text) = &item.description {
        grid[y + 1].write(x, stop, &cut_to(text, room, item.path), Style::MUTED);
    }
}

/// Where an item's first line's right-hand parts end, before its switch and its `›`: the letter's
/// capsule starts here, its cells kept when the item is `keyed`.
pub(super) fn right_edge(t: &Trail, list: (u16, u16)) -> u16 {
    list.1.saturating_sub(1 + if t.keyed { LETTER_CELLS } else { 0 })
}

/// A `width` x 2 tile on rows `y` and `y + 1` from column `x`, its cells left blank: its glyph in its
/// hue, which the painter centres in the shape (a cell cannot hold a glyph between two rows, nor
/// a wide one in one cell); the fallback drawn instead when no loaded face has the glyph.
pub(super) fn push_tile(t: &Tile, y: usize, x: u16, width: u16, shapes: &mut Vec<Shape>) {
    shapes.push(Shape { glyph: Some((t.glyph, t.fallback, t.tint)), ..ring_shape(y, x, width, 2, ShapeKind::Tile) });
}

/// `text` cut to `room` cells: at its end, or in its middle when it is a path.
pub(super) fn cut_to(text: &str, room: u16, path: bool) -> String {
    if path { truncate_middle(text, room) } else { truncate(text, room) }
}

/// `name` from column `x`, cut before `stop`, the characters at `marks` (character positions) in
/// the accent. The column after it.
fn marked(g: &mut Grid, x: u16, stop: u16, name: &str, marks: &[u32]) -> u16 {
    let shown = truncate(name, stop.saturating_sub(x));
    // A cut name ends with `…`, which matched nothing.
    let whole = shown.chars().count().saturating_sub(usize::from(shown != name));
    let mut x = x;
    let mut buf = [0; 4];
    for (i, c) in shown.chars().enumerate() {
        let hit = i < whole && u32::try_from(i).is_ok_and(|i| marks.binary_search(&i).is_ok());
        x = g.write(x, stop, c.encode_utf8(&mut buf), if hit { Style::ACCENT } else { Style::NORMAL });
    }
    x
}
