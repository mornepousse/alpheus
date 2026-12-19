//! Tools mode: the drill, the chips, the panel and the binds level, and the states a tool's check delivers.

use super::*;

impl Launcher {
    /// The Tools menu alone (`alpheus-launch --tools`): the root of its catalog, no modes row, no
    /// apps, no windows.
    pub fn for_tools(config: LauncherConfig, catalog: ToolsCatalog, history: History, now: u64) -> Launcher {
        let mut l = Launcher::new(config, Mode::Tools);
        l.origin = Origin::Tools;
        l.history = history;
        l.now = now;
        l.tools = Some(ToolsState::new(catalog));
        l.refilter();
        l
    }

    /// The Tools catalog of a Mod+Space open (its typed search ranks the entries, the `/` prefix
    /// jumps in): refilters, keeping the selection by identity like `set_entries`. A catalog with
    /// no entry installs nothing (the `/` stays text). It drops an opened panel: a `--tools` open
    /// must open it again (`open_panel`).
    pub fn set_tools(&mut self, catalog: ToolsCatalog) {
        if catalog.entries.is_empty() {
            return;
        }
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.tools = Some(ToolsState::new(catalog));
        self.tool_level_key = None;
        self.ranker.forget();
        self.refilter_keeping(kept);
    }

    /// The wallpaper folder the Tools catalog's Wallpaper built-in lists (`ToolsState::with_folder`),
    /// once its catalog is set; nothing without one.
    pub fn set_tools_folder(&mut self, dir: Option<PathBuf>) {
        self.tools = self.tools.take().map(|t| t.with_folder(dir));
    }

    pub fn tools(&self) -> Option<&ToolsState> {
        self.tools.as_ref()
    }

    /// The bindings the host read for `Outcome::OpenBinds`: the Keybindings level opens on them,
    /// its query empty, ← and Esc back on the row it was entered from.
    pub fn open_binds(&mut self, binds: Binds) {
        let from = self.binds_from.take().unwrap_or(0);
        let Some(t) = self.tools.as_mut() else { return };
        t.open_binds(binds, from);
        self.level_changed();
    }

    /// `alpheus-launch --binds`: the Keybindings level opened on `binds` with nothing beneath it,
    /// so Esc and ← close the box instead of landing on a panel never shown.
    pub fn open_binds_alone(&mut self, binds: Binds) {
        let Some(t) = self.tools.as_mut() else { return };
        t.open_binds_alone(binds);
        self.level_changed();
    }

    /// Whether the Tools mode shows the Keybindings level.
    pub fn at_binds(&self) -> bool {
        self.mode == Mode::Tools && self.tools.as_ref().is_some_and(|t| t.binds().is_some())
    }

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
        let recent = panel::recent_entries(&t.catalog, &self.history.tool_ids_newest_first(), panel::RECENT_MAX);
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
    fn at_panel(&self) -> bool {
        self.mode == Mode::Tools && self.query.is_empty() && self.tools.as_ref().is_some_and(ToolsState::at_panel)
    }

    /// The panel's list as the view lays it out: scrolled to tool `top`, the selected tool (none
    /// on an empty list) shown whole.
    fn panel_window(&self) -> (usize, Option<usize>) {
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

    /// The rows the `Source::Tool` hits index.
    pub fn tool_rows(&self) -> &[ToolRow] {
        match &self.tools {
            Some(t) if self.tool_flat_shown => t.flat().0,
            Some(_) => &self.tool_level,
            None => &[],
        }
    }

    /// A state the reader read: the row's switch.
    pub fn adopt_state(&mut self, entry: usize, on: Option<bool>) {
        let Some(t) = self.tools.as_mut() else { return };
        t.adopt_state(entry, on);
        self.reshape();
    }

    /// A `choices_cmd` delivery: false when stale. A failed read leaves the level empty and says so.
    pub fn adopt_choices(&mut self, entry: usize, token: u64, lines: Vec<String>, failed: bool) -> bool {
        let Some(t) = self.tools.as_mut() else { return false };
        if !t.adopt_choices(entry, token, lines, failed) {
            return false;
        }
        if failed {
            self.message = Some("could not read the choices".into());
        }
        self.ranker.forget();
        self.refilter();
        true
    }

    /// The question's instant, while one is pending (the host's one timer).
    pub fn tools_deadline(&self) -> Option<Instant> {
        self.tools.as_ref().and_then(ToolsState::next_deadline)
    }

    /// True when the question expired at `now`: its row is redrawn.
    pub fn tools_expire(&mut self, now: Instant) -> bool {
        self.tools.as_mut().is_some_and(|t| t.expire(now))
    }

    /// The keys that mean something else in the Tools mode; the rest (editing, moving)
    /// is the common handling.
    // Left in a typed query is spelled out, so it never falls to a later arm.
    #[allow(clippy::match_same_arms)]
    pub(super) fn apply_tools(&mut self, k: Key) -> Option<Outcome> {
        if self.letters_live()
            && let Key::Char(c) = k
        {
            return self.tools_letter(c);
        }
        Some(match k {
            // Backspace after `/` or Space at the panel's root: the letters again.
            Key::Backspace if self.query.is_empty() && self.searching => {
                self.searching = false;
                Outcome::Redraw
            }
            Key::Backspace if self.query.is_empty() => {
                if self.tools_up() {
                    Outcome::Redraw
                } else if self.origin == Origin::Apps {
                    self.back_to_all()
                } else {
                    Outcome::Nothing
                }
            }
            Key::Left if self.query.is_empty() => {
                if self.tools_up() {
                    Outcome::Redraw
                } else if self.at_binds() {
                    // A `--binds` open: nothing beneath the level, ← closes as Esc does.
                    Outcome::Close
                } else {
                    Outcome::Nothing
                }
            }
            // On the panel's search a row's chips; nothing else moves the row.
            Key::Left => self.step_chip(-1).unwrap_or(Outcome::Nothing),
            Key::Right => match self.step_chip(1) {
                Some(o) => o,
                None => self.tools_drill(),
            },
            Key::Escape => {
                if self.tools_up() {
                    Outcome::Redraw
                } else {
                    Outcome::Close
                }
            }
            Key::Enter => self.tools_enter(),
            // The panel's tabs, wrapping; a new tab opens on its first tool.
            Key::Tab | Key::BackTab if self.at_panel() => {
                let step = if k == Key::Tab { 1 } else { -1 };
                if self.tools.as_mut().is_some_and(|t| t.next_tab(step)) {
                    self.ranker.forget();
                    self.refilter();
                    Outcome::Redraw
                } else {
                    Outcome::Nothing
                }
            }
            // The Keybindings level's tabs (All, then each group), wrapping.
            Key::Tab | Key::BackTab if self.at_binds() => {
                let step = if k == Key::Tab { 1 } else { -1 };
                if self.tools.as_mut().is_some_and(|t| t.next_bind_tab(step)) {
                    self.ranker.forget();
                    self.refilter();
                    Outcome::Redraw
                } else {
                    Outcome::Nothing
                }
            }
            Key::Tab | Key::BackTab | Key::CtrlEnter | Key::Delete => Outcome::Nothing,
            _ => return None,
        })
    }

    /// A character at the panel's root while letters are live: `/` or Space starts the search (and is
    /// not typed), a shown tool's letter runs it as Enter on its row would (asks, drills), any other
    /// character falls through to be typed, starting the search with it.
    fn tools_letter(&mut self, c: char) -> Option<Outcome> {
        if c == '/' || c == ' ' {
            self.searching = true;
            self.acted = Some(Key::Char(c));
            return Some(Outcome::Redraw);
        }
        let (top, selected) = self.panel_window();
        let (k, row) = self.tools.as_ref().and_then(|t| t.letter(c, top, selected))?;
        self.acted = Some(Key::Char(c));
        // On its row (home lists the tab's tools in order): a question shows there and the second
        // Enter answers it.
        if self.results.get(k).is_some_and(|h| matches!(h.source, Source::Tool(i) if self.tool_rows().get(i).is_some_and(|r| r.id == row)))
        {
            self.selected = k;
            self.moved = true;
            self.keep_visible();
        }
        Some(self.tools_activate(row))
    }

    /// Up one level (the query dropped, the parent's selection back): false at the root.
    fn tools_up(&mut self) -> bool {
        let Some(selected) = self.tools.as_mut().and_then(ToolsState::up) else { return false };
        self.query.clear();
        self.searching = false;
        self.message = None;
        // The parent's list may have as many rows as the one left: its facts are not that list's.
        self.ranker.forget();
        self.refilter();
        self.selected = selected.min(self.results.len().saturating_sub(1));
        self.keep_visible();
        true
    }

    /// What leaving the Tools mode drops, by whichever way it is left.
    pub(super) fn forget_tools(&mut self) {
        // The Tools list's prepared facts are not another mode's, whatever its row count.
        self.ranker.forget();
        self.searching = false;
        if let Some(t) = self.tools.as_mut() {
            t.cancel_read();
            // A prompt's query is an answer, not a filter: it stays in no other mode, and the
            // Tools mode does not come back to the prompt.
            if t.prompting() {
                t.up();
                self.query.clear();
            }
            // Nor does it come back to the bindings: they are dropped with their level, and the
            // level's rows with them (their text holds each binding's combo and description).
            if t.binds().is_some() {
                t.up();
                self.query.clear();
                self.tool_level = Vec::new();
                self.tool_level_hits = Vec::new();
                self.tool_level_key = None;
            }
        }
    }

    fn back_to_all(&mut self) -> Outcome {
        self.forget_tools();
        self.mode = Mode::All;
        self.by_prefix = false;
        self.query.clear();
        self.refilter();
        Outcome::BackToAll
    }

    /// The selected Tools row's identity.
    fn selected_tool(&self) -> Option<RowId> {
        match self.selected_hit()?.source {
            Source::Tool(i) => self.tool_rows().get(i).map(|r| r.id),
            _ => None,
        }
    }

    /// ←/→ on the selected row of the panel's search: picks the chip `step` places away (stopping at
    /// either end). None when the row has no chips.
    fn step_chip(&mut self, step: i32) -> Option<Outcome> {
        let Some(RowId::Entry(e)) = self.selected_tool().filter(|_| self.panel_search()) else { return None };
        let t = self.tools.as_mut()?;
        t.chips(e)?;
        Some(if t.step_chip(e, step) { Outcome::Redraw } else { Outcome::Nothing })
    }

    /// → on a category or an entry with choices opens it like Enter; elsewhere nothing.
    fn tools_drill(&mut self) -> Outcome {
        let drills = match (self.selected_tool(), &self.tools) {
            (Some(RowId::Category(_)), _) => true,
            (Some(RowId::Entry(e)), Some(t)) => t
                .catalog
                .entries
                .get(e)
                .is_some_and(|e| !matches!(e.choices, crate::features::launcher::tools::catalog::Choices::None) || e.ask.is_some()),
            _ => false,
        };
        if drills { self.tools_enter() } else { Outcome::Nothing }
    }

    pub(super) fn tools_enter(&mut self) -> Outcome {
        // The prompt's answer is the query, moved out whole: nothing of it stays in the box.
        if self.tools.as_ref().is_some_and(ToolsState::prompting) {
            let text = std::mem::take(&mut self.query);
            let typed = !text.is_empty();
            return match self.tools.as_mut().and_then(|t| t.submit(text)) {
                Some(Step::Run(action)) => Outcome::Activate(Activation::Tool(action)),
                // A blank answer: a line of spaces was emptied, so the screen shows it.
                _ if typed => Outcome::Redraw,
                _ => Outcome::Nothing,
            };
        }
        // A row of the panel's search with chips runs its entry with the picked one.
        let chip = |e: usize| self.tools.as_ref().and_then(|t| t.chip(e)).filter(|_| self.panel_search());
        match self.selected_tool() {
            Some(RowId::Entry(e)) if let Some(k) = chip(e) => self.tools_activate(RowId::Choice(e, k)),
            Some(row) => self.tools_activate(row),
            None => Outcome::Nothing,
        }
    }

    /// Enter on `row` of the open level (or of the flat search): opens, asks, or hands the action out.
    /// A dim row with no place to turn it on: the box stays open, and its help line says why.
    fn say(&mut self, reason: String) -> Outcome {
        self.show_message(reason);
        Outcome::Redraw
    }

    fn tools_activate(&mut self, row: RowId) -> Outcome {
        let now = self.at.unwrap_or_else(Instant::now);
        // The flat search's index means nothing in the level it drills into: restore the top.
        let query_empty = self.query.is_empty();
        let selected = self.selected;
        let Some(step) = self.tools.as_mut().map(|t| {
            // A typed query's index means nothing in the level: `up` restores the row's real place.
            let selected = if query_empty { selected } else { t.here(row) };
            t.enter(&self.config.tools, row, selected, now)
        }) else {
            return Outcome::Nothing;
        };
        match step {
            Step::Binds(at) => {
                self.binds_from = Some(at);
                Outcome::OpenBinds
            }
            Step::Drill(job) => {
                self.level_changed();
                job.map_or(Outcome::Redraw, Outcome::ReadChoices)
            }
            Step::Ask => Outcome::Asked,
            Step::Wait => Outcome::Nothing,
            Step::Run(action) => Outcome::Activate(Activation::Tool(action)),
            Step::Say(reason) => self.say(reason),
        }
    }

    /// The open level changed (a drill, a jump): a fresh query and rows, the first selected.
    fn level_changed(&mut self) {
        self.query.clear();
        self.searching = false;
        self.message = None;
        self.ranker.forget();
        self.refilter();
    }

    /// A Mod+Space hit on a tool: runs it as the Tools box would; one that
    /// drills or must ask switches the box to the Tools mode, at its level.
    pub(super) fn tool_from_all(&mut self, i: usize) -> Outcome {
        use crate::features::launcher::tools::catalog::Choices;
        let Some(row) = self.tool_rows().get(i).map(|r| r.id) else { return Outcome::Nothing };
        let Some(t) = self.tools.as_mut() else { return Outcome::Nothing };
        let (entry, choice) = match row {
            RowId::Entry(e) => (e, None),
            RowId::Choice(e, k) => (e, Some(k)),
            RowId::Category(_) | RowId::Prompt(_) | RowId::Bind(_) => return Outcome::Nothing,
        };
        let Some(e) = t.catalog.entries.get(entry) else { return Outcome::Nothing };
        // The fixed choice's own text, for the entries whose choices ask differently (the scan's sweep).
        let chosen = match (&e.choices, choice) {
            (Choices::Fixed(lines), Some(k)) => lines.get(k).map(String::as_str),
            _ => None,
        };
        let (confirm, with_choices) = (e.confirm || e.ask_for(chosen).is_some(), !matches!(e.choices, Choices::None));
        if choice.is_none() && with_choices {
            let step = t.goto_choices(&self.config.tools, entry);
            self.enter_tools_mode();
            return match step {
                Step::Drill(Some(job)) => Outcome::ReadChoices(job),
                _ => Outcome::Redraw,
            };
        }
        if !confirm {
            // Nothing to ask: the action itself, as `ToolsState::enter` would hand it out.
            let now = self.at.unwrap_or_else(Instant::now);
            return match t.enter(&self.config.tools, row, 0, now) {
                Step::Say(reason) => self.say(reason),
                Step::Run(action) => Outcome::Activate(Activation::Tool(action)),
                // The Keybindings level opens in the Tools mode, at the entry's level.
                Step::Binds(_) => {
                    t.goto_entry(entry);
                    self.enter_tools_mode();
                    self.binds_from = self.tools.as_mut().map(|t| t.here(row));
                    Outcome::OpenBinds
                }
                _ => Outcome::Nothing,
            };
        }
        // A confirm entry or choice: the box goes to its level with its question asked, so the
        // question, its expiry and its timer are the Tools mode's only.
        match choice {
            Some(_) => {
                t.goto_choices(&self.config.tools, entry);
            }
            None => t.goto_entry(entry),
        }
        self.enter_tools_mode();
        let at =
            self.results.iter().position(|h| matches!(h.source, Source::Tool(i) if self.tool_rows().get(i).is_some_and(|r| r.id == row)));
        if let Some(at) = at {
            self.selected = at;
            self.keep_visible();
        }
        self.tools_activate(row)
    }

    /// The box becomes the Tools mode at the level the state is already on.
    fn enter_tools_mode(&mut self) {
        self.mode = Mode::Tools;
        self.by_prefix = false;
        self.level_changed();
    }
}

#[cfg(test)]
mod tests;
