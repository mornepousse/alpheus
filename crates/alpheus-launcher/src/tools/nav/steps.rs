//! What moves a Tools level: the state reads, going up, drilling, Enter, the question's answer and its deadline.

use super::*;
use crate::tools::nav::job::Job;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::step::Step;
use crate::tools::nav::tool_action::ToolAction;
use crate::tools::{Counts, StateJob};

impl ToolsState {
    /// The reads of every entry's `state`, in file order, or none.
    pub fn state_job(&self, config: &ToolsConfig) -> Option<Job> {
        let jobs: Vec<StateJob> = self
            .catalog
            .entries
            .iter()
            .enumerate()
            .filter_map(|(entry, e)| match e.kind {
                EntryKind::User(i) => {
                    config.entries.get(i).and_then(|c| Some(StateJob { entry, position: c.position, argv: c.state.clone()? }))
                }
                EntryKind::Builtin(_) => None,
            })
            .collect();
        (!jobs.is_empty()).then_some(Job::States(jobs, Counts::default()))
    }

    /// The state of `entry`, read: a switch on its row (None: unknown, no switch).
    pub fn adopt_state(&mut self, entry: usize, on: Option<bool>) {
        if let Some(slot) = self.states.get_mut(entry) {
            *slot = on;
            self.rev += 1;
        }
    }

    pub fn state_of(&self, entry: usize) -> Option<bool> {
        self.states.get(entry).copied().flatten()
    }

    /// Back to the root with nothing open or pending (the `/` prefix jumps in at the root).
    pub fn reset(&mut self) {
        self.stack.clear();
        self.level = Level::Root;
        self.drop_binds();
        self.question = None;
        self.dynamic = None;
        self.reading = false;
        self.token += 1;
        self.rev += 1;
    }

    /// Drops the choices read the open level waits for: its late delivery is stale.
    pub fn cancel_read(&mut self) {
        self.reading = false;
        self.token += 1;
    }

    /// Opens the level of `row` (`selected`: the row's index, restored by `up`).
    pub(super) fn open(&mut self, level: Level, selected: usize) {
        self.stack.push((self.level, selected));
        self.level = level;
        self.question = None;
        self.rev += 1;
    }

    /// Goes up one level: the selection to restore, or None at the root. A choices level that is
    /// left drops its lines and its token (a late delivery is stale).
    pub fn up(&mut self) -> Option<usize> {
        let (level, selected) = self.stack.pop()?;
        if matches!(self.level, Level::Choices { .. }) {
            self.dynamic = None;
            self.reading = false;
            self.token += 1;
        }
        if self.level == Level::Binds {
            self.drop_binds();
        }
        self.level = level;
        self.question = None;
        self.rev += 1;
        Some(selected)
    }

    /// Opens the choices of `entry`, a `choices_cmd` one or the wallpaper's with the read to start.
    pub(super) fn drill_choices(&mut self, config: &ToolsConfig, entry: usize, selected: usize) -> Step {
        self.open(Level::Choices { entry }, selected);
        self.dynamic = None;
        self.reading = false;
        self.token += 1;
        self.rev += 1;
        let Some(e) = self.catalog.entries.get(entry) else { return Step::Drill(None) };
        let job = match (&e.choices, e.kind) {
            (Choices::Command, EntryKind::User(i)) => {
                config.entries.get(i).and_then(|c| Some((c.position, c.choices_cmd.clone()?))).map(|(position, argv)| {
                    self.reading = true;
                    Job::Choices { entry, position, argv, token: self.token }
                })
            }
            (Choices::Command, EntryKind::Builtin(b)) if BUILTINS.get(b).is_some_and(|b| b.action == BuiltinAction::Wallpaper) => {
                self.folder.clone().map(|dir| {
                    self.reading = true;
                    Job::Folder { entry, dir, token: self.token }
                })
            }
            _ => None,
        };
        Step::Drill(job)
    }

    /// Enter on `row` at `now` (`selected`: its index, for `up`). A confirm entry or choice asks
    /// first (`confirm::ask`: the second activation counts from 0.4 s to 3 s).
    pub fn enter(&mut self, config: &ToolsConfig, row: RowId, selected: usize, now: Instant) -> Step {
        match row {
            RowId::Category(c) => {
                self.open(Level::Category(c), selected);
                Step::Drill(None)
            }
            RowId::Entry(e) => {
                let Some(entry) = self.catalog.entries.get(e) else { return Step::Drill(None) };
                if let Some(why) = &entry.blocked {
                    self.question = None;
                    return blocked_step(why);
                }
                if matches!(entry.kind, EntryKind::Builtin(b) if BUILTINS.get(b).is_some_and(|b| b.action == BuiltinAction::Binds)) {
                    self.question = None;
                    return Step::Binds(self.through_category(e, selected));
                }
                if !matches!(entry.choices, Choices::None) {
                    let selected = self.through_category(e, selected);
                    return self.drill_choices(config, e, selected);
                }
                if entry.ask.is_some() {
                    let selected = self.through_category(e, selected);
                    return self.drill_prompt(e, None, selected);
                }
                let action = self.action(e, None, None);
                self.answer(row, entry.confirm, action, now)
            }
            RowId::Choice(e, k) => {
                let Some(entry) = self.catalog.entries.get(e) else { return Step::Drill(None) };
                let Some(choice) = self.choice_lines(e).get(k).cloned() else { return Step::Drill(None) };
                if entry.ask_for(Some(&choice)).is_some() {
                    // From the root's flat search the prompt goes down through the entry's
                    // choices, so Esc lands on them.
                    let selected = if matches!(self.level, Level::Root) {
                        let at = self.through_category(e, selected);
                        self.drill_choices(config, e, at);
                        k
                    } else {
                        selected
                    };
                    return self.drill_prompt(e, Some(choice), selected);
                }
                let confirm = entry.confirm;
                let action = self.action(e, Some(choice), None);
                self.answer(row, confirm, action, now)
            }
            // A prompt's answer is the typed text (`submit`); a binding is shown, never run
            // (docs/features/tools-menu.md, "Keybindings").
            RowId::Prompt(_) | RowId::Bind(_) => Step::Wait,
        }
    }

    /// From the root's flat search an entry of a category goes down through that category, as
    /// the breadcrumb shows: ← and Esc land on it. Returns the selection to restore in the next
    /// level (`selected` when already below the root).
    pub(super) fn through_category(&mut self, e: usize, selected: usize) -> usize {
        // The panel has no category level (its categories are tabs): Esc lands on the tool's row.
        if self.home.is_some() && self.level == Level::Root {
            return self.position(Level::Root, RowId::Entry(e));
        }
        if let (Level::Root, Some(c)) = (self.level, self.catalog.entries.get(e).and_then(|e| e.category)) {
            // `up` lands on the category's row, the root row the entry is reached through.
            let from = self.position(Level::Root, RowId::Category(c));
            self.open(Level::Category(c), from);
            return self.position(Level::Category(c), RowId::Entry(e));
        }
        selected
    }

    /// Opens the prompt of `entry`, after `choice` when it has choices.
    pub(super) fn drill_prompt(&mut self, entry: usize, choice: Option<String>, selected: usize) -> Step {
        self.open(Level::Prompt { entry }, selected);
        self.asked = choice;
        Step::Drill(None)
    }

    /// Whether the open level is a prompt: the model's query is then the answer, not a filter.
    pub fn prompting(&self) -> bool {
        matches!(self.level, Level::Prompt { .. })
    }

    /// Enter in the prompt with `text`: the action, with the text whole. A blank text runs
    /// nothing. None when no prompt is open.
    pub fn submit(&mut self, text: String) -> Option<Step> {
        let Level::Prompt { entry } = self.level else { return None };
        if text.trim().is_empty() {
            return Some(Step::Wait);
        }
        Some(Step::Run(self.action(entry, self.asked.clone(), Some(text))))
    }

    /// The action of catalog entry `entry`, a built-in's or a user entry's.
    pub(super) fn action(&self, entry: usize, choice: Option<String>, text: Option<String>) -> ToolAction {
        match self.catalog.entries.get(entry).map(|e| e.kind) {
            Some(EntryKind::Builtin(index)) => ToolAction::Builtin { index, choice, text },
            _ => ToolAction::User { entry, choice, text },
        }
    }

    pub(super) fn answer(&mut self, row: RowId, confirm: bool, action: ToolAction, now: Instant) -> Step {
        if !confirm {
            self.question = None;
            return Step::Run(action);
        }
        match confirm::ask(&mut self.question, row, now) {
            ConfirmStep::Run => Step::Run(action),
            ConfirmStep::Ask => Step::Ask,
            ConfirmStep::Wait => Step::Wait,
        }
    }

    /// Whether the question pending is `row`'s.
    pub fn asking(&self, row: RowId) -> bool {
        self.question.as_ref().is_some_and(|(r, _)| *r == row)
    }

    /// Cancels the question (any other key, another row): true when one was pending.
    pub fn cancel(&mut self) -> bool {
        self.question.take().is_some()
    }

    /// The question's instant, when one is pending: the host arms its one timer for it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.question.as_ref().map(|(_, until)| *until)
    }

    /// True when the question expired at `now` (its row is redrawn).
    pub fn expire(&mut self, now: Instant) -> bool {
        confirm::expire(&mut self.question, now)
    }

    /// A `choices_cmd` delivery for the open level: false when stale (another token, a level
    /// left). `failed` leaves the level empty (the caller says so).
    pub fn adopt_choices(&mut self, entry: usize, token: u64, lines: Vec<String>, failed: bool) -> bool {
        let waiting = matches!(self.level, Level::Choices { entry: e } if e == entry) && self.reading && token == self.token;
        if !waiting {
            return false;
        }
        self.reading = false;
        self.dynamic = (!failed).then_some((entry, lines));
        self.rev += 1;
        true
    }

    /// The index of `row` among the rows the open level lists (0 when absent).
    pub fn here(&mut self, row: RowId) -> usize {
        let level = self.level;
        self.position(level, row)
    }

    /// The index of `id` among the rows `level` lists (0 when absent).
    pub(super) fn position(&mut self, level: Level, id: RowId) -> usize {
        let saved = std::mem::replace(&mut self.level, level);
        let at = self.rows().iter().position(|r| r.id == id).unwrap_or(0);
        self.level = saved;
        at
    }

    /// Jumps straight to `entry`'s level (a Mod+Space hit that must ask or drill): its category
    /// with the root above, or the root. The stack holds the row each level came through, so up
    /// lands on it. The caller selects the row.
    pub fn goto_entry(&mut self, entry: usize) {
        self.stack.clear();
        self.level = Level::Root;
        self.drop_binds();
        self.question = None;
        self.cancel_read();
        self.rev += 1;
        if let Some(c) = self.catalog.entries.get(entry).and_then(|e| e.category) {
            let at = self.position(Level::Root, RowId::Category(c));
            self.stack.push((Level::Root, at));
            self.level = Level::Category(c);
        }
    }

    /// Jumps to the choices of `entry`: its category and the root above. Returns the read to
    /// start for a `choices_cmd` entry.
    pub fn goto_choices(&mut self, config: &ToolsConfig, entry: usize) -> Step {
        self.goto_entry(entry);
        let at = self.position(self.level, RowId::Entry(entry));
        self.drill_choices(config, entry, at)
    }
}

/// Enter on a dim row: the built-in row of the place that turns it on, run as that row; else its
/// reason, said in the box, which stays open.
fn blocked_step(why: &Blocked) -> Step {
    match why.tab().and_then(|id| BUILTINS.iter().position(|b| b.id == id)) {
        Some(index) => Step::Run(ToolAction::Builtin { index, choice: None, text: None }),
        None => Step::Say(why.reason().into_owned()),
    }
}
