//! The Super+X panel of the Tools mode: its size, its letters, its search and its clicks.

use super::*;

impl Launcher {
    /// Opens the Super+X panel in a box of `columns` × `rows` cells (sized once, for the open's
    /// output), when `[tools] panel` is on: the root's letters then run their tools. Off, the root
    /// stays the list of categories with no letter.
    pub fn open_panel(&mut self, columns: u16, rows: u16) {
        if !self.config.tools.panel {
            return;
        }
        // A Mod+Space box never shows the panel: its Tools mode is a jump.
        if self.origin != Origin::Tools {
            return;
        }
        let Some(t) = self.tools.as_mut() else { return };
        let recent = recent_entries(&t.catalog, &self.history.tool_ids_newest_first(), RECENT_MAX);
        t.open_panel(columns, rows, recent);
        // The root lists the panel's All tab from now on.
        self.ranker.forget();
        self.refilter();
    }

    /// The cells the panel's box was sized to (columns, rows), at any level of the open
    /// (`view::tools_layout`). None when no panel was opened (today's box).
    pub fn panel_size(&self) -> Option<(u16, u16)> {
        self.tools.as_ref()?.panel_size()
    }

    /// Whether a letter runs its tool: the Tools mode at its panel's root, nothing typed, no search
    /// asked, never in a Mod+Space box nor after its `/` prefix (a typed path never runs a tool).
    pub fn letters_live(&self) -> bool {
        self.origin != Origin::Apps && self.at_panel() && !self.searching && !self.by_prefix
    }

    /// The Tools mode shows the panel's root: opened as the panel, with nothing typed (a typed
    /// query lists the flat search instead).
    pub(super) fn at_panel(&self) -> bool {
        self.mode == Mode::Tools && self.query.is_empty() && self.tools.as_ref().is_some_and(ToolsState::at_panel)
    }

    /// The panel's list as the view lays it out: scrolled to tool `top`, the selected tool (none
    /// on an empty list) shown whole.
    pub(super) fn panel_window(&self) -> (usize, Option<usize>) {
        (self.top, (!self.results.is_empty()).then_some(self.selected))
    }

    /// The eighths of a row of the panel's list pane in the box drawn (`view::fit`).
    pub fn set_pane_eighths(&mut self, eighths: usize) {
        if let Some(t) = self.tools.as_mut() {
            t.set_pane_eighths(eighths);
        }
    }

    /// Whether the Tools mode shows the panel's search: its panel open at the root, a query typed.
    pub fn panel_search(&self) -> bool {
        self.mode == Mode::Tools && !self.query.trim().is_empty() && self.tools.as_ref().is_some_and(|t| t.panel().is_some())
    }

    /// The positions of the characters the panel's search matched in result `index`'s name.
    pub fn tool_marks(&self, index: usize) -> &[u32] {
        self.tool_marks.get(index).map_or(&[], Vec::as_slice)
    }

    /// A click on the panel's tab `tab`, or the Keybindings level's: opens it as Tab would, on its
    /// first row. On the panel it ends the search; on the level, as Tab there, the typed query
    /// stays and filters inside the group. Nothing without a panel at the root or the level, or
    /// such a tab.
    pub fn click_tab(&mut self, tab: usize) -> Outcome {
        let binds = self.at_binds();
        let open = |t: &mut ToolsState| if binds { t.open_bind_tab(tab) } else { t.open_tab(tab) };
        if self.mode != Mode::Tools || !self.tools.as_mut().is_some_and(open) {
            return Outcome::Nothing;
        }
        if let Some(t) = self.tools.as_mut() {
            t.cancel();
        }
        if !binds {
            self.query.clear();
            self.searching = false;
        }
        self.message = None;
        self.ranker.forget();
        self.refilter();
        Outcome::Redraw
    }

    /// A click on chip `chip` of result `index` in the panel's search: selects the row and picks
    /// the chip, as ←/→ would; it never runs it (Enter does). Nothing off the search, on a row
    /// without such a chip, or on the chip already picked of the selected row.
    pub fn click_chip(&mut self, index: usize, chip: usize) -> Outcome {
        // As `click`: the instant given for this click is spent, whatever it does.
        self.at = None;
        if !self.panel_search() {
            return Outcome::Nothing;
        }
        let Some(RowId::Entry(e)) = self.results.get(index).and_then(|h| match h.source {
            Source::Tool(i) => self.tool_rows().get(i).map(|r| r.id),
            _ => None,
        }) else {
            return Outcome::Nothing;
        };
        let Some(t) = self.tools.as_mut() else { return Outcome::Nothing };
        let picked = t.pick_chip(e, chip);
        // The chip already picked still selects its row when another one was.
        if !picked && (t.chip(e) != Some(chip) || self.selected == index) {
            return Outcome::Nothing;
        }
        // As any other key would: a pending question is dropped.
        if let Some(t) = self.tools.as_mut() {
            t.cancel();
        }
        self.message = None;
        self.moved = true;
        self.selected = index;
        self.keep_visible();
        Outcome::Redraw
    }
}
