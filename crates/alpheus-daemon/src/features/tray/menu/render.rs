//! The tray menu's size in cells and its drawing as a boxed surface.

use super::{BACK, EMPTY, MENU_MAX_COLUMNS, MENU_MIN_COLUMNS, MORE_ABOVE, MORE_BELOW, Menu, SUBMENU};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{self, Boxed};
use alpheus_bar::widgets::list;
use alpheus_bar::widgets::row::{self, Row};
use alpheus_session_bus::codec::menu::layout::Layout;
use alpheus_session_bus::codec::menu::menu_node::MenuNode;
use alpheus_session_bus::codec::menu::toggle::Toggle;

impl Menu {
    /// Box size in cells for the current level, within the output's cells, counting the one-cell ring
    /// (a row each side, a column each side) that `render` hands to `boxed::boxed` and the painter's pixel
    /// frame replaces.
    pub(crate) fn size(&self, layout: &Layout, max_columns: u16, max_rows: u16) -> (u16, u16) {
        let entries = self.entries(layout);
        let toggles = if entries.iter().any(|e| e.props.toggle.is_some()) { 2 } else { 0 };
        let entry_width = entries
            .iter()
            .filter(|e| !e.is_separator())
            .map(|e| 4 + toggles + text_width(e.label()) + if e.has_submenu() { 2 } else { 0 })
            .max()
            .unwrap_or_else(|| 4 + text_width(EMPTY));
        let header_width = match self.header() {
            0 => 0,
            _ => 6 + layout.node(self.level().parent).map_or(0, |n| text_width(n.label())),
        };
        let content = (self.header() + entries.len().max(1)).min(usize::from(u16::MAX - 2)) as u16;
        let wanted = content + 2;
        // A menu that scrolls carries ▴/▾ marks after the text, with a blank cell before them.
        let mark_room = u16::from(wanted > max_rows);
        let columns = (entry_width.max(header_width) + mark_room).clamp(MENU_MIN_COLUMNS, MENU_MAX_COLUMNS).min(max_columns);
        // Never more than the output allows, even when it offers fewer than 3 rows (there is no
        // sane menu box below that, but returning more than `max_rows` would be worse: the caller
        // asked for a hard bound). Inside a submenu, aim for header + one entry + the ring's two rows (4)
        // when the output allows it, so the selection (never on the header) has somewhere to show;
        // at the root, aim for the usual 3 (one entry + the ring's two rows).
        let floor = (u16::from(self.header() == 1) + 1 + 2).min(max_rows);
        let rows = wanted.clamp(floor, max_rows);
        (columns, rows)
    }

    /// `rows`: the content rows, header included (size's height − the ring's 2).
    pub(crate) fn set_rows(&mut self, rows: usize) {
        self.rows = rows.max(1);
    }

    /// The first entry shown: the level's own, moved just enough to keep the selection visible
    /// with no blank row at the bottom (the rows may have shrunk since it was set).
    pub(super) fn top(&self, entries: &[&MenuNode]) -> usize {
        let l = self.level();
        list::keep_visible(self.selected_index(entries).unwrap_or(l.top), l.top, self.entry_rows(), entries.len())
    }

    /// The menu as a boxed surface of `columns` × `rows` cells (`size`'s, a one-cell ring included,
    /// which `boxed::boxed` drops: the painter draws the frame in pixels). In it: a `◂ parent` header
    /// row below a submenu's top (MUTED), entries (toggle column ✓ / ● when any entry of the level has
    /// a toggle and its state is 1; label NORMAL or MUTED when disabled; "▸" right for submenus;
    /// separators drawn as lines; selection SELECTED, toggles ACCENT2), and at the right end of the first and last
    /// entry rows a ▴ / ▾ when more lie above / below.
    pub(crate) fn render(&self, layout: &Layout, columns: u16, rows: u16) -> Boxed {
        let entries = self.entries(layout);
        let selected = self.selected_index(&entries);
        let toggles = entries.iter().any(|e| e.props.toggle.is_some());
        let header = self.header();
        let shown = usize::from(rows.saturating_sub(2)).saturating_sub(header);
        let top = self.top(&entries);
        let mut out = Vec::with_capacity(usize::from(rows));
        let mut separators = Vec::new();
        out.push(Grid::empty(columns));
        if header == 1 {
            let mut g = Grid::empty(columns);
            let parent = layout.node(self.level().parent).map_or("", MenuNode::label);
            let row = Row { icon: Some(BACK), icon_style: Style::MUTED, text: parent, right: "", style: Style::MUTED, selected: false };
            row::row(&mut g, 1, columns.saturating_sub(1), &row);
            out.push(g);
        }
        // The rows carrying the scroll marks: the first / last entry row shown (a separator line
        // never carries one: the nearest entry row does).
        let is_entry = |r: &usize| entries.get(top + r).is_some_and(|e| !e.is_separator());
        let above = (top > 0).then(|| (0..shown).find(is_entry)).flatten();
        let below = (top + shown < entries.len()).then(|| (0..shown).rev().find(is_entry)).flatten();
        let mut marks = Vec::new();
        for r in 0..shown {
            let i = top + r;
            let Some(e) = entries.get(i) else {
                let mut g = Grid::empty(columns);
                if entries.is_empty() && r == 0 {
                    g.write(2, columns.saturating_sub(1), EMPTY, Style::MUTED);
                }
                out.push(g);
                continue;
            };
            if e.is_separator() {
                separators.push(out.len());
                out.push(Grid::empty(columns));
                continue;
            }
            let mark = match (e.props.toggle, e.props.toggle_state) {
                (Some(Toggle::Checkmark), Some(1)) => '✓',
                (Some(Toggle::Radio), Some(1)) => '●',
                _ => ' ',
            };
            let mut g = Grid::empty(columns);
            let row = Row {
                icon: toggles.then_some(mark),
                icon_style: Style::ACCENT2,
                text: e.label(),
                right: if e.has_submenu() { SUBMENU } else { "" },
                style: if e.is_enabled() { Style::NORMAL } else { Style::MUTED },
                selected: selected == Some(i),
            };
            // A marked row ends one cell earlier, so a blank cell separates its text from the mark.
            let mark = if below == Some(r) {
                Some(MORE_BELOW)
            } else if above == Some(r) {
                Some(MORE_ABOVE)
            } else {
                None
            };
            let end = columns.saturating_sub(1 + u16::from(mark.is_some()));
            row::row(&mut g, 1, end, &row);
            if let Some(m) = mark {
                marks.push((out.len(), m));
            }
            out.push(g);
        }
        // The marks go in the pad cell at the end of the first and last entry rows (no frame stroke
        // carries them).
        for (row, mark) in marks {
            put_mark(&mut out, row, columns, mark);
        }
        out.push(Grid::empty(columns));
        boxed::boxed(&out, &separators, None)
    }
}

/// Writes `mark` in the pad cell at the end of row `row` (ring coordinates, `columns` wide), in
/// the selection's SELECTED style when the row is selected and MUTED otherwise.
fn put_mark(rows: &mut [Grid], row: usize, columns: u16, mark: char) {
    let Some(g) = rows.get_mut(row) else { return };
    let column = columns.saturating_sub(2);
    // The blank cell before the mark is SELECTED on a selected row: the band is that style all along.
    let style = match g.cells().get(usize::from(column).saturating_sub(1)) {
        Some(c) if c.style == Style::SELECTED => Style::SELECTED,
        _ => Style::MUTED,
    };
    g.write(column, column + 1, &mark.to_string(), style);
}
