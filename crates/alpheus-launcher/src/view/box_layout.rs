//! `BoxLayout`, the cells of the launcher's box, and how it is sized on an output.

use crate::view::panel;
use alpheus_bar::layout::grid::Grid;
use alpheus_paint::overlay::cells::box_size;

pub const BOX_COLUMNS: u16 = 60;
/// The widest the Super+X panel's box is asked, its ring left out: 104 cells (about
/// 106 with the ring), room for the list and the detail card side by side.
pub const PANEL_COLUMNS: u16 = 104;
/// The blank column the Tools mode keeps inside the frame at each side: a shape drawn from there
/// is as far from the frame as the search field's chip is from the top (the painter's margin is
/// measured to a text's first column, one cell in).
pub(super) const TOOLS_INSET: u16 = 1;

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
    pub(super) fn pane_end(&self) -> u16 {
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
pub(super) fn blank(b: &BoxLayout) -> Grid {
    Grid::empty(b.columns)
}

/// `b` with its results' pane ending where the panel's list pane does (`end`, exclusive): a level
/// below the panel's root draws its rows there, its card at the right (`panel::tools::level_card`).
pub(super) fn list_pane(b: &BoxLayout, end: u16) -> BoxLayout {
    BoxLayout { preview_columns: b.columns.saturating_sub(end + TOOLS_INSET + 2), ..*b }
}

/// The box's logical size: the layout's cells without the ring of one blank cell its numbers count
/// (the ring of `BoxLayout`), plus the pixel frame's room around them.
pub fn layout_size(
    layout: &BoxLayout,
    advance_phys: f32,
    row_height: u32,
    scale: i32,
    frame: &alpheus_paint::border::frame::Frame,
) -> (u32, u32) {
    box_size(layout.columns.saturating_sub(2), layout.rows.saturating_sub(2), advance_phys, row_height, scale, frame)
}
