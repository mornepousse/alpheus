//! The command panel drawn from a `Sheet`: search field, tabs, list, card and footer.
//!
//! The list sits beside the selected item's card. Every number is in the ring's coordinates; what a source puts in the
//! sheet is its own module.
//!
//! See: docs/features/tools-menu.md ("The command panel").

use crate::state::launcher::Launcher;
use crate::tools::panel::page::panel_page;
use crate::view::box_layout::{BoxLayout, TOOLS_INSET, blank};
use crate::view::hints::{capsule, key_hints};
use crate::view::icons::SEARCH_ICON;
use crate::view::render::ring_shape;
use crate::view::sheet::Sheet;
use crate::view::sheet::card::Card;
use crate::view::sheet::field::Field;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{self, Boxed, Shape, ShapeKind};
use alpheus_bar::widgets::list::{EIGHTHS, tail, wrap};
use alpheus_ipc::launcher_ipc::scrub::wipe;
use std::borrow::Cow;
mod card_actions;
pub(super) mod chips;
pub mod files;
pub(super) mod launcher;
mod launcher_cards;
mod launcher_items;
mod launcher_text;
mod layout;
mod list_row;
pub(super) mod tab_fit;
#[cfg(test)]
mod tests;
pub(super) mod tools;

use card_actions::draw_actions;
use list_row::{cut_to, draw_label, item_row, push_tile};
use tab_fit::strip;

/// The rows around the panes: the ring's two, the search field, a blank row (the P1 render's gap),
/// the tabs, the line under them, the line over the footer, the footer.
pub(super) const CHROME_ROWS: u16 = 8;
/// The panes' lines the box asks for: the planned 30-row box less its chrome, room for six
/// two-line tools even when each sits under its own section label (18 lines, the worst case).
pub(super) const PANE_ROWS: u16 = 22;
/// The narrowest list and card side by side: below, the list takes the box alone.
const SPLIT_COLUMNS: u16 = 80;
/// The most lines a description takes in the card.
const CARD_DESCRIPTION_LINES: usize = 3;
/// The cells a switch takes at a tool's right, its gap included.
const SWITCH_CELLS: u16 = 3;
/// The narrowest search field (its chip's columns) that still shows the `Super` `X` capsules
/// beside the magnifier and the placeholder.
const KEY_HINT_COLUMNS: u16 = 56;
/// What a masked field draws for each character typed.
const MASK: char = '•';
/// The search field's cursor: a thin bar, as a block would spill past the chip's rounded edge.
const CURSOR: &str = "▏";
/// What a picked chip's and the open tab's text is drawn in: the surface's background kept under
/// it (a filled cell would square the pill).
const ON_ACCENT: Style = Style { fg: Tint::OnAccent, bg: Tint::Bg, bold: true };
/// What separates the items of a placeholder that lists several.
pub(in crate::view) const ITEM_SEPARATOR: &str = " · ";
/// The cells of a tool's letter capsule at the right of its row: the letter between two blanks.
const LETTER_CELLS: u16 = 3;

/// Where the panel's parts lie in a box (ring coordinates, ends exclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Geometry {
    /// The tab strip's row; none when the box collapses it.
    pub(super) tabs: Option<usize>,
    /// The line under the tabs (or under the blank row, without them).
    pub(super) line: usize,
    pub(super) pane_top: usize,
    pub(super) pane_rows: usize,
    /// The list pane's columns.
    pub(super) list: (u16, u16),
    /// The detail card's columns, when the box has room for it.
    pub(super) card: Option<(u16, u16)>,
}

/// The tabs a strip shows: each drawn tab's index, first column, width and name; whether tabs are
/// cut off at the left and at the right.
pub(super) struct Strip<'a> {
    pub(super) tabs: Vec<(usize, u16, u16, Cow<'a, str>)>,
    cut_left: bool,
    cut_right: bool,
}

/// The box's chrome rows: the tab row is one of them, collapsed when the menu has one mode.
pub(super) const fn chrome_rows(tabs: bool) -> u16 {
    if tabs { CHROME_ROWS } else { CHROME_ROWS - 1 }
}

pub(super) fn geometry(b: &BoxLayout) -> Geometry {
    let (start, end) = (1 + TOOLS_INSET, b.columns.saturating_sub(1 + TOOLS_INSET));
    let inner = end.saturating_sub(start);
    // About 60 % for the list, the rest for the card, one blank column between.
    let (list, card) = if inner >= SPLIT_COLUMNS {
        let list_end = start + inner * 3 / 5;
        ((start, list_end), Some((list_end + 1, end)))
    } else {
        ((start, end), None)
    };
    let line = if b.tabs { 4 } else { 3 };
    Geometry { tabs: b.tabs.then_some(3), line, pane_top: line + 1, pane_rows: pane_lines(b), list, card }
}

/// The model's page in box `b`: the Tools panel's one tool per two lines of its pane
/// (`Launcher::set_list_rows`), the launcher's items by the lines its rows take, at most
/// `launcher.toml`'s `rows`; the Tools mode's list outside its panel, the box's list rows.
pub fn model_rows(l: &Launcher, b: &BoxLayout) -> usize {
    if l.panel_size().is_some() {
        let (capacity, gap) = panel_page(pane_lines(b));
        ((capacity + gap) / (2 * EIGHTHS as usize + gap)).max(1)
    } else if l.mode == crate::matching::mode::Mode::Tools {
        usize::from(b.list_rows)
    } else {
        launcher::page(l, b)
    }
}

/// The lines of the panel's list pane in box `b`.
pub fn pane_lines(b: &BoxLayout) -> usize {
    usize::from(b.rows.saturating_sub(chrome_rows(b.tabs)))
}

/// Fits `l` to box `b`: its page (`model_rows`) and, at the panel, its pane's lines, so a letter
/// reaches only the tools this box draws.
pub fn fit(l: &mut Launcher, b: &BoxLayout) {
    l.set_list_rows(model_rows(l, b));
    if l.panel_size().is_some() {
        l.set_pane_eighths(panel_page(pane_lines(b)).0);
    }
}

/// The panel's home, drawn in `b`.
pub(super) fn render(l: &Launcher, b: &BoxLayout) -> Boxed {
    tools::sheet(l).map_or_else(Boxed::default, |s| render_sheet(&s, b))
}

/// `s` drawn in `b`.
pub(super) fn render_sheet(s: &Sheet, b: &BoxLayout) -> Boxed {
    let rows = usize::from(b.rows);
    let g = geometry(b);
    let mut shapes = Vec::new();
    let mut grid: Vec<Grid> = (0..rows).map(|_| blank(b)).collect();
    if let Some(row) = grid.get_mut(1) {
        field(b, row, &mut shapes, 1, &s.field, s.look);
    }
    if let Some(y) = g.tabs
        && let Some(row) = grid.get_mut(y)
    {
        tab_strip(&s.tabs, s.open_tab.unwrap_or(0), b, row, &mut shapes, (y, s.look));
    }
    // From the blank row under the field to the footer's line, rows move up by the look's lift.
    let lift = s.look.lift();
    for (y, row) in grid.iter_mut().enumerate() {
        row.set_nudge(layout::row_nudge(s.look, rows, y));
    }
    let placed = layout::list(s, &g);
    let inset = s.look.inset();
    // Whether an item drawn carries a letter: the footer offers `a-z` only then (read off this
    // window, never a second one).
    let mut letters = false;
    for p in &placed {
        for cell in &mut grid[p.slot..p.slot + p.cells] {
            cell.set_nudge(p.nudge);
        }
        match &s.rows[p.index] {
            SheetRow::Label { dot, text } => draw_label(*dot, text, (g.list.0 + inset, g.list.1), &mut grid[p.slot]),
            SheetRow::Item(item) => {
                letters |= item.trail.letter.is_some();
                item_row(item, s.selected == Some(p.tool), p.slot, (g.list, s.look), &mut grid, &mut shapes);
            }
        }
    }
    if g.pane_rows > 0 && !placed.iter().any(|p| p.item) {
        grid[g.pane_top].write(g.list.0 + inset, g.list.1, s.empty, Style::MUTED);
    }
    // The card's lines are rows of their own (the overlay) under the panel's look: the list's gaps
    // move its rows by fractions of a row, and the card must not follow them.
    let card_at = shapes.len();
    let mut overlay = Vec::new();
    if let (Some(card), Some(columns)) = (&s.card, g.card) {
        let pane = (g.pane_top, g.pane_rows);
        if s.look == Look::Panel {
            let mut lines: Vec<Grid> = (0..g.pane_rows).map(|_| blank(b)).collect();
            draw_card(card, s.look, columns, pane, (&mut lines, g.pane_top), &mut shapes);
            for (i, mut line) in lines.into_iter().enumerate().filter(|(_, l)| l.cells().iter().any(|c| c.ch != ' ')) {
                line.set_nudge(-lift);
                overlay.push((g.pane_top + i - 1, line.without_edges()));
            }
        } else {
            draw_card(card, s.look, columns, pane, (&mut grid, 0), &mut shapes);
        }
    }
    let card_end = shapes.len();
    let footer = rows.saturating_sub(2);
    if let Some(row) = grid.get_mut(footer) {
        let (start, end) = (1 + TOOLS_INSET, b.columns.saturating_sub(1 + TOOLS_INSET));
        if let Some(m) = s.message {
            row.write(start + 1, end, &truncate(m, end.saturating_sub(start + 1)), Style::ERROR);
        } else {
            let hints = match s.letter_hints {
                Some(h) if letters => h,
                _ => s.hints,
            };
            key_hints(row, &mut shapes, footer, start, end, hints);
        }
    }
    let mut boxed = boxed::boxed(&grid, &[g.line, rows.saturating_sub(3)], None);
    // A shape moves with the rows it covers; the card's own lie on the overlay's rows, and the
    // card's bottom stays on the pane's, so the card takes the half row the lift gives back.
    let nudge = |row: usize| boxed.rows.get(row).map_or(0, Grid::nudge);
    for (i, sh) in shapes.iter_mut().enumerate() {
        sh.nudge = if (card_at..card_end).contains(&i) {
            (-lift, -lift)
        } else {
            (nudge(sh.row), nudge((sh.row + usize::from(sh.rows)).saturating_sub(1)))
        };
    }
    if let Some(card) = shapes.get_mut(card_at).filter(|sh| sh.kind == ShapeKind::Card) {
        card.nudge.1 = 0;
    }
    boxed.overlay = overlay;
    boxed.shapes = shapes;
    boxed
}

/// The search field on row `y`: a chip across the box, the magnifier, `crumb` (a level's
/// breadcrumb, cut from the left when too long), the text and its cursor (the placeholder while
/// the text is empty), and at its right the field's keys in capsules when it is at least
/// `KEY_HINT_COLUMNS` wide.
pub(super) fn field(b: &BoxLayout, g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, f: &Field, look: Look) {
    let (start, end) = (1 + TOOLS_INSET, b.pane_end().saturating_sub(TOOLS_INSET));
    // Under the panel's look the field has the tiles' ring, and its keys stand inside it.
    let (chip, key) = match look {
        Look::Panel => (ShapeKind::Ringed(Tint::Pill), ShapeKind::Key(Tint::Selection)),
        Look::Classic => (ShapeKind::Chip(Tint::Pill), ShapeKind::Chip(Tint::Selection)),
    };
    shapes.push(ring_shape(y, start, end.saturating_sub(start), 1, chip));
    let mut stop = end.saturating_sub(1);
    if !f.keys.is_empty() && end.saturating_sub(start) >= KEY_HINT_COLUMNS {
        let mut x = stop;
        for name in f.keys.iter().rev() {
            x = x.saturating_sub(text_width(name) + 2);
            capsule(g, shapes, y, x, stop, name, key);
            x = x.saturating_sub(1);
        }
        stop = x;
    }
    let mut x = g.write(start + 1, stop, &SEARCH_ICON.to_string(), Style::MUTED);
    x = g.write(x, stop, " ", Style::NORMAL);
    if let Some(crumb) = f.crumb {
        let crumb = tail(crumb, stop.saturating_sub(x) / 2);
        x = g.write(x, stop, &crumb, Style::BOLD_ACCENT);
        x = g.write(x, stop, " ", Style::NORMAL);
    }
    // One cell kept for the cursor, one for the margin; a masked field never copies its text.
    let room = stop.saturating_sub(x).saturating_sub(2);
    let mut shown = if f.masked { tail(&MASK.to_string().repeat(f.text.chars().count()), room) } else { tail(f.text, room) };
    x = g.write(x, stop, &shown, Style::NORMAL);
    wipe(&mut shown);
    x = g.write(x, stop, CURSOR, Style::ACCENT);
    if f.text.is_empty() {
        g.write(x + 1, stop, cut_at_item(&f.placeholder, stop.saturating_sub(x + 1)), Style::MUTED);
    }
}

/// `text` cut after its last whole ` · `-separated item that fits `room` cells: a list of items
/// never ends mid-item. A text with no separator is returned whole, left to the grid's clip.
pub(in crate::view) fn cut_at_item(text: &str, room: u16) -> &str {
    if text_width(text) <= room || !text.contains(ITEM_SEPARATOR) {
        return text;
    }
    let mut kept = "";
    for (end, _) in text.match_indices(ITEM_SEPARATOR).chain([(text.len(), "")]) {
        if text_width(&text[..end]) > room {
            break;
        }
        kept = &text[..end];
    }
    kept
}

/// The tab strip on row `y`: a pill per tab of `names`, the `active` one filled, `‹` and `›` at
/// the cut ends.
pub(super) fn tab_strip(
    names: &[Cow<'_, str>],
    active: usize,
    b: &BoxLayout,
    g: &mut Grid,
    shapes: &mut Vec<Shape>,
    (y, look): (usize, Look),
) {
    let s = strip(names, active, b);
    for (i, x, w, name) in &s.tabs {
        let active = *i == active;
        let tint = if active { Tint::AccentContainer } else { Tint::Pill };
        shapes.push(ring_shape(y, *x, *w, 1, if look == Look::Panel { ShapeKind::Ringed(tint) } else { ShapeKind::Chip(tint) }));
        g.write(x + 1, x + w - 1, name, if active { ON_ACCENT } else { Style::NORMAL });
    }
    let (start, end) = (1 + TOOLS_INSET, b.columns.saturating_sub(1 + TOOLS_INSET));
    if s.cut_left {
        g.write(start, start + 1, "‹", Style::MUTED);
    }
    if s.cut_right {
        g.write(end.saturating_sub(1), end, "›", Style::MUTED);
    }
}

/// The selected item's card over `columns` and the pane's rows: its tile, its title in bold right
/// under it, its lines dim, its description wrapped, a thin line, its actions with their keys at
/// the right, and after a blank line its tail. A line that does not fit is left out. `grid` holds
/// the rows from ring row `base` down.
pub(super) fn draw_card(
    card: &Card,
    look: Look,
    columns: (u16, u16),
    (top, rows): (usize, usize),
    (grid, base): (&mut [Grid], usize),
    shapes: &mut Vec<Shape>,
) {
    shapes.push(ring_shape(top, columns.0, columns.1.saturating_sub(columns.0), u16::try_from(rows).unwrap_or(u16::MAX), ShapeKind::Card));
    let (x, end) = (columns.0 + 2, columns.1.saturating_sub(2));
    let width = end.saturating_sub(x);
    // The last line inside the card, one blank line kept under it.
    let bottom = (top + rows).saturating_sub(1);
    let mut y = top + 1;
    // A line of the card at `y`, from column `from`, when it fits: `y` then moves past it.
    let put_at = |grid: &mut [Grid], y: &mut usize, from: u16, text: &str, style: Style, path: bool| {
        if *y < bottom {
            // The card may show a history row's text: the copy is overwritten before it is freed.
            let mut cut = cut_to(text, end.saturating_sub(from), path);
            grid[*y - base].write(from, end, &cut, style);
            wipe(&mut cut);
            *y += 1;
        }
    };
    let put = |grid: &mut [Grid], y: &mut usize, text: &str, style: Style| put_at(grid, y, x, text, style, false);
    let fits = y + 2 <= bottom;
    match look {
        // The panel's: the name and the first dim line on the tile's two rows, beside it, then
        // one blank row.
        Look::Panel => {
            let beside = x + look.tile_columns() + 1;
            if fits {
                if let Some(t) = &card.tile {
                    push_tile(t, y, x, look.tile_columns(), shapes);
                }
                let mut at = y;
                put_at(grid, &mut at, beside, &card.title, Style::BOLD, false);
                if let Some((text, style)) = card.lines.first() {
                    put_at(grid, &mut at, beside, text, *style, card.path == Some(0));
                }
                y += 3;
            } else {
                put(grid, &mut y, &card.title, Style::BOLD);
            }
            for (i, (text, style)) in card.lines.iter().enumerate().skip(1) {
                put_at(grid, &mut y, x, text, *style, card.path == Some(i));
            }
        }
        // The launcher's: the title right under the tile, then each line under the one before
        // (the P1 render's rhythm).
        Look::Classic => {
            if fits {
                if let Some(t) = &card.tile {
                    push_tile(t, y, x, look.tile_columns(), shapes);
                }
                y += 2;
            }
            put(grid, &mut y, &card.title, Style::BOLD);
            for (i, (text, style)) in card.lines.iter().enumerate() {
                put_at(grid, &mut y, x, text, *style, card.path == Some(i));
            }
        }
    }
    if let Some(d) = card.description {
        let mut lines = wrap(d, width);
        // The rule and the actions keep their rows under a whole text.
        let below = card.actions.len() + usize::from(!card.actions.is_empty());
        let most = if card.whole { bottom.saturating_sub(y + below).max(CARD_DESCRIPTION_LINES) } else { CARD_DESCRIPTION_LINES };
        // What is cut off is overwritten too.
        lines.iter_mut().skip(most).for_each(wipe);
        lines.truncate(most);
        for line in &mut lines {
            put(grid, &mut y, line, Style::NORMAL);
            wipe(line);
        }
    }
    // A rule over the actions: a card with none (Ctrl+K's list shows them instead) has no rule.
    if !card.actions.is_empty() {
        put(grid, &mut y, &"─".repeat(usize::from(width)), Style::MUTED);
    }
    let Some(below) = draw_actions(card, columns, (grid, base), shapes, ((x, end), (y, bottom))) else { return };
    y = below;
    if let Some(last) = card.tail {
        y += 1;
        put(grid, &mut y, last, Style::MUTED);
    }
}
