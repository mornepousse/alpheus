//! `ToolsState`'s Super+X panel: opened at a size, its tabs, and the letters that run a tool.

use crate::tools::nav::ToolsState;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::panel;
use crate::tools::panel::Panel;
use crate::tools::panel::page::window;
use crate::tools::panel::panel_row::PanelRow;

impl ToolsState {
    /// Opens the Tools menu as the Super+X panel, its box sized to `columns` × `rows` cells, on its
    /// All tab with `recent` as its Recent section. The caller decides whether the panel is on
    /// (`[tools] panel`). From then on the root lists the open tab's tools.
    pub fn open_panel(&mut self, columns: u16, rows: u16, recent: Vec<usize>) {
        // No room (a very short or narrow output): not opened, the root and the box stay today's.
        self.panel = (columns > 0 && rows > 0).then_some((columns, rows));
        self.pane_eighths = panel::page::panel_page(usize::from(rows)).0;
        self.home = self.panel.map(|_| Panel::build(&self.catalog, &recent, 0));
        self.recent = recent;
        self.rev += 1;
    }

    /// The panel, at its root (docs/features/tools-menu.md, "The command panel").
    pub fn panel(&self) -> Option<&Panel> {
        self.home.as_ref().filter(|_| self.level == Level::Root)
    }

    /// Opens the tab `step` places from the open one, wrapping: false with no panel at the root or
    /// with All the only tab (nothing to rebuild, nothing to redraw).
    pub fn next_tab(&mut self, step: i32) -> bool {
        let Some(home) = self.panel().filter(|p| p.tabs.len() > 1) else { return false };
        let n = i64::try_from(home.tabs.len()).unwrap_or(1).max(1);
        let to = (i64::try_from(home.active).unwrap_or(0) + i64::from(step)).rem_euclid(n);
        self.open_tab(usize::try_from(to).unwrap_or(0))
    }

    /// Opens tab `tab` (an index into `Panel::tabs`, a click on it): false with no panel at the
    /// root or no such tab.
    pub fn open_tab(&mut self, tab: usize) -> bool {
        if self.panel().is_none_or(|p| tab >= p.tabs.len()) {
            return false;
        }
        self.home = Some(Panel::build(&self.catalog, &self.recent, tab));
        self.rev += 1;
        true
    }

    /// The cells the box was sized to at open, at any level: the box keeps its size for the whole open.
    pub fn panel_size(&self) -> Option<(u16, u16)> {
        self.panel
    }

    /// Whether the root shows as the panel's: opened by `open_panel` and at the root.
    pub fn at_panel(&self) -> bool {
        self.panel.is_some() && self.level == Level::Root
    }

    /// The eighths of a row of the panel's list pane in the box drawn (the view, at each layout).
    pub fn set_pane_eighths(&mut self, eighths: usize) {
        self.pane_eighths = eighths;
    }

    /// The open tab's tools the pane draws whole, the list scrolled to tool `top` and tool
    /// `selected` selected: (index into `Panel::tools`, entry), in row order.
    fn drawn(&self, top: usize, selected: Option<usize>) -> Vec<(usize, usize)> {
        let Some(panel) = self.panel() else { return Vec::new() };
        let (lines, start) = window(&panel.rows, top, selected, self.pane_eighths, panel::page::panel_page(0).1);
        lines
            .iter()
            .filter(|x| x.drawn(start, self.pane_eighths))
            .filter_map(|x| if let PanelRow::Tool(e) = x.row { Some((x.tool, e)) } else { None })
            .collect()
    }

    /// The tool the letter `c` runs, the list scrolled to `top` with `selected` selected: one the
    /// open tab draws whose letter it is, its capsule on screen (index into `Panel::tools`, row;
    /// a tool drawn twice is its first row). A tool listed but not drawn, or not listed, leaves
    /// its letter inert (the key starts the search): no key runs what the user did not see.
    pub fn letter(&self, c: char, top: usize, selected: Option<usize>) -> Option<(usize, RowId)> {
        self.drawn(top, selected)
            .into_iter()
            .find(|&(_, e)| self.catalog.entries.get(e).is_some_and(|e| e.letter == Some(c)))
            .map(|(k, e)| (k, RowId::Entry(e)))
    }

    /// Whether a letter runs anything at the panel's root: one of the tools drawn carries a capsule.
    pub fn root_letters(&self, top: usize, selected: Option<usize>) -> bool {
        self.drawn(top, selected).into_iter().any(|(_, e)| self.catalog.entries.get(e).is_some_and(|e| e.letter.is_some()))
    }
}
