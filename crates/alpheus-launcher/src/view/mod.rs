//! The launcher drawn as rows of cells: every mode as the command panel's sheet (`panel`), the Tools
//! list below its root drawn here. A `Grid` written only through `Grid::write`; the painter copies it,
//! tests snapshot it. Numbers are in the coordinates of a one-cell ring, dropped by `render`.

use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::state::launcher::Launcher;
use crate::state::origin::Origin;
use crate::tools::{RowId, ToolsState, Trail};
use alpheus_bar::layout::grid::{Grid, Style, Tint, text_width, truncate};
use alpheus_bar::widgets::boxed::{self, Boxed, Edge, Shape, ShapeKind};
use alpheus_bar::widgets::row::{self, Row};
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_paint::frame::FrameInk;
use alpheus_paint::overlay::{box_size, cell_and_eighth_under_fitted};

pub const BOX_COLUMNS: u16 = 60;
/// Glyph for $PATH commands (md-console, as in icons.rs).
pub const COMMAND_ICON: char = '\u{f018d}';
/// Glyph for the calculator row (md-calculator).
pub const CALC_ICON: char = '\u{f00ec}';
/// Glyph for the web search row (md-magnify).
pub const SEARCH_ICON: char = '\u{f0349}';
/// Glyph for a pinned history row (md-pin).
pub const PIN_ICON: char = '\u{f0403}';
/// The history mode's empty input line (a bare `"` in All lists everything instead).
const CLIPBOARD_PLACEHOLDER: &str = "type to filter the clipboard history";
/// The kill list's empty input line.
const PROCESSES_PLACEHOLDER: &str = "type to filter the processes";
/// The Tools search field's placeholder at the panel's root.
const TOOLS_PLACEHOLDER: &str = "Search tools";
/// The cells of a tool's letter capsule at the right of its row: the letter between two blanks.
const LETTER_CELLS: u16 = 3;
/// The widest the Super+X panel's box is asked, its ring left out: 104 cells (about
/// 106 with the ring), room for the list and the detail card side by side.
pub const PANEL_COLUMNS: u16 = 104;
/// The blank column the Tools mode keeps inside the frame at each side: a shape drawn from there
/// is as far from the frame as the search field's chip is from the top (the painter's margin is
/// measured to a text's first column, one cell in).
const TOOLS_INSET: u16 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoxLayout {
    pub columns: u16,
    pub rows: u16,
    /// Row of the first result.
    pub list_top: u16,
    pub list_rows: u16,
    /// 0 when no preview panel is reserved (a script menu, or an output too narrow).
    pub preview_columns: u16,
    /// Whether the panel keeps its tab row: a one-mode menu (dmenu, switcher, calculator...)
    /// collapses it and the box is a line shorter.
    pub tabs: bool,
}

impl BoxLayout {
    /// First column after the results' pane: the divider when the preview
    /// shows, the right frame otherwise.
    fn pane_end(&self) -> u16 {
        if self.preview_columns > 0 { self.columns.saturating_sub(self.preview_columns + 2) } else { self.columns.saturating_sub(1) }
    }
}

/// The most of the output the panel's box takes (docs/features/tools-menu.md, "The command
/// panel"): 90 % of its columns, 80 % of its rows. `launcher.toml`'s `rows` does not cap it; it still caps every other mode.
fn panel_cap(output_columns: u16, output_rows: u16) -> (u16, u16) {
    let share = |cells: u16, tenths: u32| u16::try_from(u32::from(cells) * tenths / 10).unwrap_or(u16::MAX);
    (share(output_columns, 9), share(output_rows, 8))
}

/// The cells the panel's panes may fill on this output: `PANEL_COLUMNS` across and
/// `panel::PANE_ROWS` down at most (six two-line tools and their labels), within the cap less the
/// box's ring and chrome, so `tools_layout` never cuts it.
pub fn panel_room(output_columns: u16, output_rows: u16) -> (u16, u16) {
    panel_room_for(output_columns, output_rows, true)
}

/// `panel_room` for a box that keeps its tab row (`tabs`) or collapses it.
pub fn panel_room_for(output_columns: u16, output_rows: u16, tabs: bool) -> (u16, u16) {
    let (columns, rows) = panel_cap(output_columns, output_rows);
    (columns.saturating_sub(2).min(PANEL_COLUMNS), rows.saturating_sub(panel::chrome_rows(tabs)).min(panel::PANE_ROWS))
}

/// The Tools box sized to the panel's `wanted` cells (columns, rows), decided once per open
/// and kept at every level: the panes and the ring across; the ring, the search field, the tabs,
/// a line, the panes, a line and the footer down (a level below draws its list from under the
/// search field). Never more than `panel_cap`, nor less than `BOX_COLUMNS`
/// when the cap leaves room for it; no preview panel.
pub fn tools_layout(output_columns: u16, output_rows: u16, wanted: (u16, u16)) -> BoxLayout {
    let (columns, rows) = panel_cap(output_columns, output_rows);
    tools_box(columns, rows, wanted)
}

/// The box of every launcher mode but the Tools panel: the panel's own size on this output, a
/// line shorter without the tab row (`tabs`). `rows` in `launcher.toml` does not size it
/// (docs/decisions.md, "The launcher's box is the panel's").
pub fn launcher_layout(output_columns: u16, output_rows: u16, tabs: bool) -> BoxLayout {
    let (columns, rows) = panel_cap(output_columns, output_rows);
    sized_box(columns, rows, panel_room_for(output_columns, output_rows, tabs), tabs)
}

/// `tools_layout` within `max_columns` × `max_rows` cells, the ring counted (a size the compositor
/// imposed refits through it, the output's cap already applied when the box was asked).
pub fn tools_box(max_columns: u16, max_rows: u16, wanted: (u16, u16)) -> BoxLayout {
    sized_box(max_columns, max_rows, wanted, true)
}

/// `launcher_layout` within the cells a compositor imposed.
pub fn launcher_box(max_columns: u16, max_rows: u16, tabs: bool) -> BoxLayout {
    sized_box(max_columns, max_rows, (PANEL_COLUMNS, panel::PANE_ROWS), tabs)
}

fn sized_box(max_columns: u16, max_rows: u16, wanted: (u16, u16), tabs: bool) -> BoxLayout {
    let chrome = panel::chrome_rows(tabs);
    // Never narrower than today's box, unless the room is.
    let columns = wanted.0.saturating_add(2).min(max_columns).max(BOX_COLUMNS.min(max_columns));
    // Never under one line for the panes, even where the output has no room for it.
    let rows = wanted.1.saturating_add(chrome).min(max_rows).max(chrome + 1);
    BoxLayout { columns, rows, list_top: 2, list_rows: rows.saturating_sub(4), preview_columns: 0, tabs }
}

/// A blank row (the ring's, or one to write into).
fn blank(b: &BoxLayout) -> Grid {
    Grid::empty(b.columns)
}

/// The box's rows (ring dropped). Every mode but the Tools mode's own list is the command panel's
/// sheet (`panel::launcher_render`, `panel::render`, `binds::render`); what is left is the Tools
/// mode below the panel's root, or with `[tools] panel = false`: its search field, its rows (a
/// level's at the left of the entry's card), its footer.
pub fn render(l: &Launcher, b: &BoxLayout) -> Boxed {
    render_with(l, b, &mut AllDrawn)
}

/// Whether the fonts draw a text: the view asks it of the symbol rows it shows (`Fonts::has_glyphs`),
/// so a row whose glyph is missing is marked, never hidden.
pub trait GlyphCheck {
    fn has_glyphs(&mut self, text: &str) -> bool;
}

/// The check of a caller with no fonts (a click, a test): nothing is missing.
pub(in crate::view) struct AllDrawn;

impl GlyphCheck for AllDrawn {
    fn has_glyphs(&mut self, _: &str) -> bool {
        true
    }
}

impl GlyphCheck for alpheus_paint::fonts::Fonts {
    fn has_glyphs(&mut self, text: &str) -> bool {
        alpheus_paint::fonts::Fonts::has_glyphs(self, text)
    }
}

/// `render`, asking `glyphs` about the symbols the page shows.
pub fn render_with(l: &Launcher, b: &BoxLayout, glyphs: &mut dyn GlyphCheck) -> Boxed {
    if l.mode == Mode::Tools && panel::shown(l) {
        return Boxed { edge: edge(l), ..panel::render(l, b) };
    }
    if l.mode == Mode::Tools && binds::shown(l) {
        return Boxed { edge: edge(l), ..binds::render(l, b) };
    }
    if panel::launcher_drawn(l) {
        return Boxed { edge: edge(l), ..panel::launcher_render(l, b, glyphs) };
    }
    // A level below the panel's root: its rows in the list pane, the entry's card at the right.
    let level = panel::level_card(l, b);
    let listed = level.map_or(*b, |(_, end, _)| list_pane(b, end));
    let mut shapes = Vec::new();
    let mut rows = vec![blank(b)];
    let end = b.pane_end();
    let mut g = blank(b);
    tools_chip(l, b, &mut g, &mut shapes, (rows.len(), sheet::Look::Classic));
    rows.push(g);
    for r in 0..usize::from(b.list_rows) {
        let mut g = blank(b);
        let index = l.top + r;
        if index < l.results.len() {
            result_row(l, &listed, &mut g, index);
            if index == l.selected && !l.selection_lost() {
                let (from, to) = (1 + TOOLS_INSET, listed.pane_end().saturating_sub(TOOLS_INSET));
                shapes.push(ring_shape(rows.len(), from, to.saturating_sub(from), 1, ShapeKind::Band));
            }
        } else if r == 0 && l.results.is_empty() {
            let text = match l.tools() {
                Some(t) if t.reading => "reading…",
                _ if l.query.trim().is_empty() => "nothing here",
                _ => "no match",
            };
            g.write(2, end, text, Style::MUTED);
        }
        rows.push(g);
    }
    let mut g = blank(b);
    match &l.message {
        Some(m) => g.write(2, end.saturating_sub(1), &truncate(m, end.saturating_sub(3)), Style::ERROR),
        None => key_hints(&mut g, &mut shapes, rows.len(), 1 + TOOLS_INSET, end.saturating_sub(TOOLS_INSET), tools_hints(l)),
    };
    rows.push(g);
    rows.push(blank(b));
    if let Some((entry, _, card)) = level {
        let top = usize::from(b.list_top);
        panel::level_detail(l, entry, card, (top, usize::from(b.list_rows)), &mut rows, &mut shapes);
    }
    let mut boxed = boxed::boxed(&rows, &[], (b.preview_columns > 0).then(|| b.pane_end()));
    boxed.shapes = shapes;
    boxed.edge = edge(l);
    boxed
}

/// `b` with its results' pane ending where the panel's list pane does (`end`, exclusive): a level
/// below the panel's root draws its rows there, its card at the right (`panel::level_card`).
fn list_pane(b: &BoxLayout, end: u16) -> BoxLayout {
    BoxLayout { preview_columns: b.columns.saturating_sub(end + TOOLS_INSET + 2), ..*b }
}

/// A shape over cells given in the ring's coordinates, as every row is built: `boxed::boxed` drops
/// the ring, the shape follows it.
fn ring_shape(row: usize, col: u16, width: u16, rows: u16, kind: ShapeKind) -> Shape {
    Shape { row: row.saturating_sub(1), col: col.saturating_sub(1), width, rows, kind, glyph: None, nudge: (0, 0) }
}

/// A key capsule on row `y` from column `x`: `key` dim between two blank cells, on a chip of
/// `tint`. The column after it; nothing drawn when it does not fit before `end`.
fn capsule(g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, x: u16, end: u16, key: &str, kind: ShapeKind) -> u16 {
    let w = text_width(key) + 2;
    if x + w > end {
        return x;
    }
    shapes.push(ring_shape(y, x, w, 1, kind));
    g.write(x + 1, x + w - 1, key, Style::MUTED);
    x + w
}

/// A footer's offer: keys, each in its capsule, then what they do.
type Hint = (&'static [&'static str], &'static str);

/// The Tools footer below the panel's home (which draws its own): the root's keys, a level's own.
fn tools_hints(l: &Launcher) -> &'static [Hint] {
    let Some(t) = l.tools() else { return &[] };
    // ← does nothing at the root; Backspace goes back to All only in a Mod+Space open.
    if t.at_root() && l.origin == Origin::Apps {
        &[(&["⏎"], "Open"), (&["⌫"], "All"), (&["Esc"], "Close")]
    } else if t.at_root() {
        &[(&["⏎"], "Open"), (&["Esc"], "Close")]
    } else if t.prompting() {
        &[(&["⏎"], "Run"), (&["Esc"], "Back")]
    } else {
        &[(&["⏎"], "Open"), (&["←", "Esc"], "Back")]
    }
}

/// `hints` left-aligned on row `y` from column `start`: each group's capsules one blank cell
/// apart, its label after them, three cells to the next group; a group that does not fit before
/// `end` is left out with the ones after it.
fn key_hints(g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, start: u16, end: u16, hints: &[Hint]) -> u16 {
    let mut x = start;
    for (keys, label) in hints {
        let need = keys.iter().map(|k| text_width(k) + 3).sum::<u16>() + text_width(label);
        if x + need > end {
            break;
        }
        for k in *keys {
            x = capsule(g, shapes, y, x, end, k, ShapeKind::Chip(Tint::Pill)) + 1;
        }
        x = g.write(x, end, label, Style::MUTED) + 3;
    }
    x
}

/// The Tools mode's search field on row `y`: a chip across the box, the magnifier, the breadcrumb
/// below the root, the query and its cursor (the placeholder at the panel's root), and at its right
/// the `Super` `X` capsules in a `--tools` open whose field is wide enough (`panel::field`), drawn
/// in `look`.
fn tools_chip(l: &Launcher, b: &BoxLayout, g: &mut Grid, shapes: &mut Vec<Shape>, (y, look): (usize, sheet::Look)) {
    let panel = l.tools().is_some_and(ToolsState::at_panel);
    let keys: &[&str] = if l.origin == Origin::Tools { &["Super", "X"] } else { &[] };
    let crumb = if panel { None } else { Some(l.tools().map_or_else(String::new, |t| t.breadcrumb())) };
    let placeholder = if panel { TOOLS_PLACEHOLDER } else { "" };
    let field = sheet::Field { text: &l.query, placeholder: placeholder.into(), keys, crumb: crumb.as_deref(), masked: false };
    panel::field(b, g, shapes, y, &field, look);
}

/// What `l`'s box has at its edges (`boxed::Edge`): shapes, in every mode: the command panel's chips,
/// bands and card, and the Tools list's search chip on its first row and capsules on its last (so
/// Mod+Space's `/` jump keeps the frame its box was sized with, whichever of the two draws it).
pub fn edge(_l: &Launcher) -> Edge {
    Edge::Shapes
}

/// The box's frame: the urgent tint while a Tools question waits for its second Enter.
pub fn frame_ink(l: &Launcher) -> FrameInk {
    if l.mode == Mode::Tools && l.tools().is_some_and(|t| t.next_deadline().is_some()) { FrameInk::Urgent } else { FrameInk::Border }
}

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
    if l.mode == Mode::Tools && panel::shown(l) {
        return Some(panel::hit(l, b, column, row, eighth));
    }
    if l.mode == Mode::Tools && binds::shown(l) {
        return Some(binds::hit(l, b, column, row));
    }
    if panel::launcher_drawn(l) {
        return Some(panel::launcher_hit(l, b, column, row, eighth));
    }
    // A level below the panel's root: the card right of its rows is no row.
    let listed = panel::level_card(l, b).map(|(_, end, _)| list_pane(b, end));
    let b = listed.as_ref().unwrap_or(b);
    if column >= 1 && column < b.pane_end() && row >= b.list_top && row < b.list_top + b.list_rows {
        let index = l.top + usize::from(row - b.list_top);
        return Some(if index < l.results.len() { Click::Result(index) } else { Click::Inside });
    }
    Some(Click::Inside)
}

/// Snapshot text: each row's text, then each row's style codes (Grid::text, Grid::styles), then the
/// lines the painter draws (a divider column).
pub fn snapshot(b: &Boxed) -> String {
    let texts: Vec<String> = b.rows.iter().map(Grid::text).collect();
    let styles: Vec<String> = b.rows.iter().map(Grid::styles).collect();
    let divider = b.divider.map_or("none".to_string(), |c| c.to_string());
    format!("{}\n\n{}\n\ndivider: {divider}", texts.join("\n"), styles.join("\n"))
}

mod binds;
mod panel;
mod rows;
mod sheet;
pub use panel::{fit, model_rows, pane_lines, preview_area, preview_cells};
pub(crate) use rows::window_title;
use rows::*;

/// The pixel frame `model`'s box is sized, hit and painted with (`edge`).
pub fn box_frame(fonts: &mut alpheus_paint::fonts::Fonts, scale: i32, model: &Launcher) -> alpheus_paint::frame::Frame {
    alpheus_surface::paint::GridPaint::boxed_frame(fonts, scale, edge(model))
}

/// The box's logical size: the layout's cells without the ring of one blank cell its numbers count
/// (the ring of `BoxLayout`), plus the pixel frame's room around them.
pub fn layout_size(layout: &BoxLayout, advance_phys: f32, row_height: u32, scale: i32, frame: &alpheus_paint::frame::Frame) -> (u32, u32) {
    box_size(layout.columns.saturating_sub(2), layout.rows.saturating_sub(2), advance_phys, row_height, scale, frame)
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
    frame: &alpheus_paint::frame::Frame,
    layout: &BoxLayout,
    size: (u32, u32),
) -> Option<(u16, u16, u8)> {
    let cells = (layout.columns.saturating_sub(2), layout.rows.saturating_sub(2));
    cell_and_eighth_under_fitted(position.0, position.1, scale, advance_phys, row_height, frame, cells, size)
        .map(|(column, row, eighth)| (column + 1, row + 1, eighth))
}

#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod tests;
