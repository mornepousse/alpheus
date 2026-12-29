//! A tool hit of the Mod+Space box: run it, or take the box into the Tools mode.

use super::*;

impl Launcher {
    /// A Mod+Space hit on a tool: runs it as the Tools box would; one that
    /// drills or must ask switches the box to the Tools mode, at its level.
    pub(super) fn tool_from_all(&mut self, i: usize) -> Outcome {
        use crate::tools::catalog::choices::Choices;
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
