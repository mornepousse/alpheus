//! The launcher drawn as rows of cells: the
//! modes row, the input line, the results, the help line; a preview panel
//! on the right when it has something to show; the frame is the painter's
//! (a pixel line, `list::Boxed`). Every row is a `Grid` written only
//! through `Grid::write` (controls become spaces, wide characters are never
//! cut): the painter copies it, tests snapshot it.
//!
//! The layout counts a ring of one blank cell all around (`BoxLayout::columns`
//! and `rows` include it, as the box-drawing frame once did): every number
//! below is in the ring's coordinates, and `render` drops the ring once
//! built (`list::boxed`).

use crate::compositor::Toplevel;
use crate::grid::{Grid, Style, Tint, text_width, truncate};
use crate::icons;
use crate::launcher::emoji;
use crate::launcher::matching::{Mode, Source, app_for_window, command_path, exec_program};
use crate::launcher::model::{Launcher, Origin};
use crate::launcher::prefix::{self, Prefix, search_url};
use crate::launcher::processes::Sig;
use crate::launcher::tools::catalog::{BUILTINS, BuiltinAction, Choices, Entry, EntryKind};
use crate::launcher::tools::nav::{RowId, ToolsState, Trail};
use crate::list::{self, Boxed, Edge, Row, Shape, ShapeKind, tail, wrap};
use crate::painter::FrameInk;
use crate::quick;
use alpheus_common::launcher_ipc::wipe;
use std::borrow::Cow;

pub const BOX_COLUMNS: u16 = 60;
pub const PREVIEW_COLUMNS: u16 = 36;
pub const MIN_COLUMNS: u16 = 24;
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
const PROMPT: &str = "❯";
/// The Tools search field's placeholder at the panel's root.
const TOOLS_PLACEHOLDER: &str = "Search tools";
/// The cells of a tool's letter capsule at the right of its row: the letter between two blanks.
const LETTER_CELLS: u16 = 3;
/// The widest the Super+X panel's box is asked, its ring left out: 104 cells (spec "Box": about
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
    /// A box sized for the command panel (`tools_box`): the launcher's modes are drawn as its
    /// sheet there, not as the list view.
    pub panel: bool,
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

/// Rows: top frame, modes row (`script`: not in a script menu, the calculator or the switcher), input line, `list_rows` results, help line, bottom frame.
/// columns = BOX_COLUMNS (+ PREVIEW_COLUMNS + 1 when `preview` and the output has room), never more than
/// output_columns - 2 nor less than MIN_COLUMNS (or the output width if smaller); list_rows =
/// min(config_rows, what the output height leaves), at least 1. `preview` reserves the panel (the host
/// passes `!script`, once per open); `render` always fills a reserved panel with the selected
/// result (2026-10-05 — there is no more toggle to gate it on).
pub fn layout(output_columns: u16, output_rows: u16, config_rows: u16, script: bool, preview: bool) -> BoxLayout {
    let room = output_columns.saturating_sub(2);
    let wide = BOX_COLUMNS + PREVIEW_COLUMNS + 1;
    let preview_columns = if preview && room >= wide { PREVIEW_COLUMNS } else { 0 };
    let wanted = if preview_columns > 0 { wide } else { BOX_COLUMNS };
    let columns = wanted.min(room).max(MIN_COLUMNS.min(output_columns));
    let chrome = if script { 4 } else { 5 };
    let list_rows = config_rows.min(output_rows.saturating_sub(chrome)).max(1);
    BoxLayout { columns, rows: chrome + list_rows, list_top: chrome - 2, list_rows, preview_columns, panel: false, tabs: false }
}

/// The most of the output the panel's box takes (spec "Box"): 90 % of its columns, 80 % of
/// its rows. `launcher.toml`'s `rows` does not cap it; it still caps every other mode.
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
/// line shorter without the tab row (`tabs`). `rows` in `launcher.toml` no longer sizes it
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
    let rows = wanted.1.saturating_add(chrome).min(max_rows).max(chrome);
    BoxLayout { columns, rows, list_top: 2, list_rows: rows.saturating_sub(4), preview_columns: 0, panel: true, tabs }
}

/// The modes row's labels and their columns [start, end).
fn mode_spans() -> Vec<(Mode, u16, u16)> {
    let mut x = 1;
    Mode::CYCLE
        .iter()
        .map(|m| {
            let w = text_width(m.label()) + 2;
            let span = (*m, x, x + w);
            x += w;
            span
        })
        .collect()
}

/// A blank row (the ring's, or one to write into).
fn blank(b: &BoxLayout) -> Grid {
    Grid::empty(b.columns)
}

fn clips_help(l: &Launcher) -> &'static str {
    if l.clips.is_empty() { "esc close" } else { "enter copy · ctrl+enter pin · del forget · esc close" }
}

fn processes_help(l: &Launcher) -> &'static str {
    if l.proc_question() {
        "enter again to force kill · any other key cancels"
    } else if l.procs.is_empty() {
        "esc close"
    } else {
        "enter quit · ctrl+enter force kill · esc close"
    }
}

fn help_text(l: &Launcher) -> &'static str {
    match l.prefixed() {
        Some((Prefix::Search, _)) => return "enter search · esc close",
        Some((Prefix::Emoji, _)) if l.config.copy.is_empty() => return "esc close",
        Some((Prefix::Emoji, _)) => return "enter copy · ctrl+enter copy name · esc close",
        Some((Prefix::Shell, _)) => return "enter run · ctrl+enter run in terminal · esc close",
        Some((Prefix::Clipboard, _)) => return clips_help(l),
        None => {}
    }
    if l.is_switcher() {
        return "enter focus · tab next · esc close";
    }
    match l.mode {
        // Drawn as capsules: `tools_hints`.
        Mode::Tools => "",
        Mode::Script => "enter choose · esc cancel",
        Mode::Clipboard => clips_help(l),
        Mode::Processes => processes_help(l),
        Mode::Calc if l.config.copy.is_empty() => "esc close",
        Mode::Calc => "enter copy · ctrl+enter copy expression · esc close",
        Mode::Commands => "enter terminal · ctrl+enter bg · tab mode · esc close",
        // No `.desktop` action to run on a window: Ctrl+Enter is just Enter again here
        // (`secondary`'s catch-all), so it is left out, like Script's line above.
        Mode::Windows => "enter focus · tab mode · esc close",
        Mode::All | Mode::Apps => "enter open · ctrl+enter action · tab mode · esc close",
    }
}

/// The box's rows (ring dropped, the preview divider as a line). Selected row SELECTED; generic name/kind MUTED right-aligned
/// ("Web browser", "window · 2", "command"); empty results → "no match" (or "scanning…" while the
/// catalog is None and nothing matched); message on the help line in Style::ERROR.
// the empty-state texts: one row per mode, so a mode keeps its own line.
#[allow(clippy::match_same_arms)]
pub fn render(l: &Launcher, b: &BoxLayout) -> Boxed {
    let tools = l.mode == Mode::Tools;
    if tools && panel::shown(l) {
        return Boxed { edge: edge(l), ..panel::render(l, b) };
    }
    if tools && binds::shown(l) {
        return Boxed { edge: edge(l), ..binds::render(l, b) };
    }
    if b.panel && panel::launcher_drawn(l) {
        return Boxed { edge: Edge::Shapes, ..panel::launcher_render(l, b) };
    }
    let unpaned = without_preview(l, b);
    let b = &unpaned;
    // A level below the panel's root: its rows in the list pane, the entry's card at the right.
    let level = if tools { panel::level_card(l, b) } else { None };
    let listed = level.map_or(*b, |(_, end, _)| list_pane(b, end));
    let mut shapes = Vec::new();
    let mut rows = vec![blank(b)];
    let end = b.pane_end();
    if l.has_modes() {
        let mut g = blank(b);
        modes_row(l, b, &mut g);
        rows.push(g);
    }
    let mut g = blank(b);
    if tools {
        tools_chip(l, b, &mut g, &mut shapes, rows.len());
    } else {
        input_row(l, b, &mut g);
    }
    rows.push(g);
    for r in 0..usize::from(b.list_rows) {
        let mut g = blank(b);
        let index = l.top + r;
        if index < l.results.len() {
            result_row(l, &listed, &mut g, index);
            if tools && index == l.selected && !l.selection_lost() {
                let (from, to) = (1 + TOOLS_INSET, listed.pane_end().saturating_sub(TOOLS_INSET));
                shapes.push(ring_shape(rows.len(), from, to.saturating_sub(from), 1, ShapeKind::Band));
            }
        } else if r == 0 && l.results.is_empty() && !l.password {
            let text = match l.mode {
                _ if let Some((p, text)) = l.prefixed() => {
                    if text.is_empty() {
                        prefix::hint(p)
                    } else {
                        "no match"
                    }
                }
                Mode::Calc => "type an expression",
                Mode::Clipboard if l.query.trim().is_empty() => prefix::hint(Prefix::Clipboard),
                Mode::Clipboard => "no match",
                Mode::Processes if l.procs.is_empty() => "no process",
                Mode::Processes => "no match",
                Mode::Tools if l.tools().is_some_and(|t| t.reading) => "reading…",
                Mode::Tools if l.query.trim().is_empty() => "nothing here",
                Mode::Tools => "no match",
                _ if l.is_switcher() => "no window open",
                _ if l.catalog.is_none() && !l.is_script() => "scanning…",
                _ => "no match",
            };
            g.write(2, end, text, Style::MUTED);
        }
        rows.push(g);
    }
    let mut g = blank(b);
    match &l.message {
        Some(m) => g.write(2, end.saturating_sub(1), &truncate(m, end.saturating_sub(3)), Style::ERROR),
        None if tools => key_hints(&mut g, &mut shapes, rows.len(), 1 + TOOLS_INSET, end.saturating_sub(TOOLS_INSET), tools_hints(l)),
        None => g.write(2, end.saturating_sub(1), &truncate(help_text(l), end.saturating_sub(3)), Style::MUTED),
    };
    rows.push(g);
    rows.push(blank(b));
    if let Some((entry, _, card)) = level {
        let top = usize::from(b.list_top);
        panel::level_detail(l, entry, card, (top, usize::from(b.list_rows)), &mut rows, &mut shapes);
    }
    // The panel is reserved for the whole open (2026-10-05: the box never
    // changes width with the selection) and, once reserved, always shows the selected
    // result (2026-10-05, after seeing the real rendering: never blank while one
    // exists — `preview_lines` picks the content, `capped_wrap` keeps it inside `budget`).
    if b.preview_columns > 0 {
        let (start, stop) = (end + 2, b.columns.saturating_sub(2));
        let interior_rows = rows.len() - 2;
        let mut lines = preview_lines(l, stop.saturating_sub(start), interior_rows);
        // A safety net, not the common path (`capped_wrap` already fits the one part that can
        // grow without bound to `interior_rows`): a fixed tail longer than the panel itself —
        // many `.desktop` Actions at the smallest `rows` configuration — can still overflow it;
        // marks the cut on the last visible line rather than dropping it silently.
        let overflow = lines.len() > interior_rows;
        let last = rows.len() - 1;
        for (i, (row, (text, style))) in rows[1..last].iter_mut().zip(lines.iter_mut()).enumerate() {
            if overflow && i + 1 == interior_rows && !text.ends_with('…') {
                text.push('…');
            }
            let mut cut = truncate(text, stop.saturating_sub(start));
            row.write(start, stop, &cut, *style);
            wipe(&mut cut);
        }
        // The panel's lines may be a history row's text: overwritten before they are freed.
        for (text, _) in &mut lines {
            wipe(text);
        }
    }
    let mut boxed = list::boxed(&rows, &[], (b.preview_columns > 0).then(|| b.pane_end()));
    boxed.shapes = shapes;
    boxed.edge = edge(l);
    boxed
}

/// `b` with its results' pane ending where the panel's list pane does (`end`, exclusive): a level
/// below the panel's root draws its rows there, its card at the right (`panel::level_card`).
fn list_pane(b: &BoxLayout, end: u16) -> BoxLayout {
    BoxLayout { preview_columns: b.columns.saturating_sub(end + TOOLS_INSET + 2), ..*b }
}

/// The layout the Tools mode draws in: no preview panel (its content, the row's name and "enter
/// run", repeats the row), the results across the box. Any other mode's is `b` itself.
fn without_preview(l: &Launcher, b: &BoxLayout) -> BoxLayout {
    if l.mode == Mode::Tools { BoxLayout { preview_columns: 0, ..*b } } else { *b }
}

/// A shape over cells given in the ring's coordinates, as every row is built: `list::boxed` drops
/// the ring, the shape follows it.
fn ring_shape(row: usize, col: u16, width: u16, rows: u16, kind: ShapeKind) -> Shape {
    Shape { row: row.saturating_sub(1), col: col.saturating_sub(1), width, rows, kind, glyph: None }
}

/// A key capsule on row `y` from column `x`: `key` dim between two blank cells, on a chip of
/// `tint`. The column after it; nothing drawn when it does not fit before `end`.
fn capsule(g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, x: u16, end: u16, key: &str, tint: Tint) -> u16 {
    let w = text_width(key) + 2;
    if x + w > end {
        return x;
    }
    shapes.push(ring_shape(y, x, w, 1, ShapeKind::Chip(tint)));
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
            x = capsule(g, shapes, y, x, end, k, Tint::Pill) + 1;
        }
        x = g.write(x, end, label, Style::MUTED) + 3;
    }
    x
}

/// The Tools mode's search field on row `y`: a chip across the box, the magnifier, the breadcrumb
/// below the root, the query and its cursor (the placeholder at the panel's root), and at its right
/// the `Super` `X` capsules in a `--tools` open whose field is wide enough (`panel::field`).
fn tools_chip(l: &Launcher, b: &BoxLayout, g: &mut Grid, shapes: &mut Vec<Shape>, y: usize) {
    let panel = l.tools().is_some_and(ToolsState::at_panel);
    let keys: &[&str] = if l.origin == Origin::Tools { &["Super", "X"] } else { &[] };
    let crumb = if panel { None } else { Some(l.tools().map_or_else(String::new, |t| t.breadcrumb())) };
    let placeholder = if panel { TOOLS_PLACEHOLDER } else { "" };
    let field = sheet::Field { text: &l.query, placeholder, keys, crumb: crumb.as_deref(), masked: false };
    panel::field(b, g, shapes, y, &field);
}

/// What `l`'s box has at its edges (`list::Edge`): a `--tools` open's Tools mode draws shapes
/// there (the search field's chip on the first row, the footer's capsules on the last, the chips,
/// bands and card from `TOOLS_INSET` in), every other box text. Mod+Space's `/` jump keeps its
/// box's frame: the box was sized for its modes row.
pub fn edge(l: &Launcher) -> Edge {
    if l.mode == Mode::Tools && l.origin == Origin::Tools { Edge::Shapes } else { Edge::Text }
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

/// Cell (column, row) inside the box → what it hits; None: outside the box.
pub fn hit(l: &Launcher, b: &BoxLayout, column: u16, row: u16) -> Option<Click> {
    if column >= b.columns || row >= b.rows {
        return None;
    }
    let b = &without_preview(l, b);
    if l.mode == Mode::Tools && panel::shown(l) {
        return Some(panel::hit(l, b, column, row));
    }
    if l.mode == Mode::Tools && binds::shown(l) {
        return Some(binds::hit(l, b, column, row));
    }
    if b.panel && panel::launcher_drawn(l) {
        return Some(panel::launcher_hit(l, b, column, row));
    }
    // A level below the panel's root: the card right of its rows is no row.
    let listed = if l.mode == Mode::Tools { panel::level_card(l, b).map(|(_, end, _)| list_pane(b, end)) } else { None };
    let b = listed.as_ref().unwrap_or(b);
    let in_pane = column >= 1 && column < b.pane_end();
    if in_pane && row >= b.list_top && row < b.list_top + b.list_rows {
        let index = l.top + usize::from(row - b.list_top);
        return Some(if index < l.results.len() { Click::Result(index) } else { Click::Inside });
    }
    if l.has_modes()
        && row == 1
        && let Some((m, _, _)) = mode_spans().into_iter().find(|(_, s, e)| (*s..*e).contains(&column) && *e <= b.pane_end())
    {
        return Some(Click::Mode(m));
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
mod preview;
mod rows;
mod sheet;
pub use panel::{fit, model_rows, pane_lines};
use preview::*;
use rows::*;

#[cfg(test)]
mod tests;
