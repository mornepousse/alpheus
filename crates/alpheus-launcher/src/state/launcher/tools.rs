//! Tools mode's keys: the drill, the chips, Enter and the level a key leaves or enters.

use super::*;

impl Launcher {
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
    pub(super) fn selected_tool(&self) -> Option<RowId> {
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
                .is_some_and(|e| !matches!(e.choices, crate::tools::catalog::choices::Choices::None) || e.ask.is_some()),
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
    pub(super) fn say(&mut self, reason: String) -> Outcome {
        self.show_message(reason);
        Outcome::Redraw
    }

    pub(super) fn tools_activate(&mut self, row: RowId) -> Outcome {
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
    pub(super) fn level_changed(&mut self) {
        self.query.clear();
        self.searching = false;
        self.message = None;
        self.ranker.forget();
        self.refilter();
    }
}
