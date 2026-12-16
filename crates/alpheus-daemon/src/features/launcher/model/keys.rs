//! The key rules: `key`, held keys, what one key does in each mode, the prefix a typed query completes.

use super::*;

impl Launcher {
    pub fn key(&mut self, k: Key) -> Outcome {
        self.key_repeat(k, false)
    }

    /// `key`, told whether it is an auto-repeat. On a history row a held Enter (Clear), Ctrl+Enter
    /// (pin) or Delete, or Delete in the recall sheet, does nothing: like the power menu, a held key repeats only to move.
    pub fn key_repeat(&mut self, k: Key, repeat: bool) -> Outcome {
        // Shift+Enter is Enter on every row but a symbol's (which can type).
        let k =
            if k == Key::ShiftEnter && !matches!(self.selected_hit().map(|h| h.source), Some(Source::Symbol(_))) { Key::Enter } else { k };
        // A held Enter in the Tools menu does nothing: it neither drills, runs
        // nor asks, so a key held past the box's closing never acts in what it opened.
        if repeat && k == Key::Enter && self.mode == Mode::Tools {
            self.at = None;
            return Outcome::Nothing;
        }
        // The same for a held letter at the panel's root: one press, one tool (and no typed run of it),
        // even once that press opened a level, a prompt or the search.
        if repeat && matches!(k, Key::Char(_)) && self.mode == Mode::Tools && (self.letters_live() || self.acted == Some(k)) {
            self.at = None;
            return Outcome::Nothing;
        }
        if !repeat {
            self.acted = None;
        }
        if repeat && matches!(k, Key::Enter | Key::CtrlEnter | Key::Delete) {
            let hit = self.selected_hit().map(|h| h.source);
            let guarded = match k {
                // A held key never signals a process: one press, one signal.
                _ if matches!(hit, Some(Source::Proc(_))) => true,
                // The same in the recall sheet: a held Delete forgets one query, not the list.
                Key::Delete if self.recall.is_some() => true,
                Key::Enter => matches!(hit, Some(Source::ClipClear)),
                _ => matches!(hit, Some(Source::Clip(_) | Source::ClipClear)),
            };
            if guarded {
                self.at = None;
                return Outcome::Nothing;
            }
        }
        let had_message = self.message.take().is_some();
        // Any key but Enter cancels the Clear question; its row is redrawn.
        let cancelled = k != Key::Enter && self.clear_asked.take().is_some();
        // The same for a Tools question.
        let cancelled_tool = k != Key::Enter && self.tools.as_mut().is_some_and(ToolsState::cancel);
        // The kill list's question is answered by Enter or asked again by Ctrl+Enter; any other key ends it.
        let cancelled_proc = !matches!(k, Key::Enter | Key::CtrlEnter) && self.proc_ask.take().is_some();
        // A letter that cancels a question at the panel's root does only that: pressing a confirm
        // tool's letter twice never runs it, nor asks again at once.
        if cancelled_tool && matches!(k, Key::Char(_)) && self.letters_live() {
            self.at = None;
            return Outcome::Redraw;
        }
        let o = self.apply(k);
        self.at = None;
        if (had_message || cancelled || cancelled_tool || cancelled_proc) && o == Outcome::Nothing { Outcome::Redraw } else { o }
    }

    fn apply(&mut self, k: Key) -> Outcome {
        // A file row's keys, or the Tools menu's, when the mode takes the key.
        if let Some(o) = self.apply_files(k).or_else(|| if self.mode == Mode::Tools { self.apply_tools(k) } else { None }) {
            return o;
        }
        let page = i32::try_from(self.list_rows).unwrap_or(i32::MAX);
        match k {
            Key::Char(c) => {
                self.query.push(c);
                let entered = self.take_prefix();
                let o = self.query_changed();
                entered.map_or(o, Outcome::EnterTools)
            }
            Key::Backspace => {
                if self.query.pop().is_some() {
                    self.query_changed()
                } else if self.by_prefix {
                    self.switch_mode(Mode::All)
                } else {
                    Outcome::Nothing
                }
            }
            Key::CtrlU => {
                if self.query.is_empty() {
                    return Outcome::Nothing;
                }
                self.query.clear();
                self.query_changed()
            }
            Key::CtrlW => {
                if self.query.is_empty() {
                    return Outcome::Nothing;
                }
                let kept = self.query.trim_end().trim_end_matches(|c: char| !c.is_whitespace()).len();
                self.query.truncate(kept);
                self.query_changed()
            }
            Key::Up | Key::CtrlP => self.move_by(-1),
            Key::Down | Key::CtrlN => self.move_by(1),
            Key::PageUp => self.move_by(-page),
            Key::PageDown => self.move_by(page),
            Key::Home => self.move_by(i32::MIN),
            Key::End => self.move_by(i32::MAX),
            Key::Tab if self.is_switcher() => self.step(1),
            Key::BackTab if self.is_switcher() => self.step(-1),
            Key::Tab => self.switch_mode(self.mode.next(self.cycle())),
            Key::BackTab => self.switch_mode(self.mode.previous(self.cycle())),
            // Forgets the selected history row (nothing on any other row).
            Key::Delete => self.delete(),
            Key::Left => self.pick_action(-1),
            Key::Right => self.pick_action(1),
            Key::Escape => Outcome::Close,
            Key::Enter => self.primary(),
            Key::CtrlEnter => self.secondary(),
            Key::ShiftEnter | Key::CtrlC | Key::CtrlShiftC => self.symbol_key(k),
            Key::CtrlK | Key::CtrlR | Key::CtrlSpace | Key::Alt(_) => Outcome::Nothing,
        }
    }

    /// Ctrl+Shift+C copies a symbol as Ctrl+C always did (Shift was ignored). Ctrl+K, R, Space and
    /// Alt+digit come with the action list.
    /// Shift+Enter and Ctrl+C mean something on a symbol row only (Shift+Enter was read as Enter
    /// anywhere else): Shift+Enter types when `type` is set, Ctrl+C copies as Enter does.
    fn symbol_key(&self, k: Key) -> Outcome {
        match self.selected_hit().map(|h| h.source) {
            Some(Source::Symbol(row)) if k == Key::ShiftEnter => self.symbol_typed(row),
            Some(Source::Symbol(row)) => self.symbol(row, false),
            _ => Outcome::Nothing,
        }
    }

    /// In All mode (not already entered by a prefix), a query equal to a
    /// configured prefix switches to that mode and is consumed.
    /// The `/` prefix jumps into the Tools menu at its root (only with a catalog to show), and
    /// returns the read of its states.
    fn take_prefix(&mut self) -> Option<Option<Job>> {
        if self.mode != Mode::All || self.by_prefix {
            return None;
        }
        let p = &self.config.prefixes;
        let mode = if self.query == p.commands {
            Mode::Commands
        } else if self.query == p.windows {
            Mode::Windows
        } else if !p.tools.is_empty() && self.query == p.tools && self.tools.is_some() {
            Mode::Tools
        } else if !p.files.is_empty() && self.query == p.files && self.files_on() {
            Mode::Files
        } else {
            return None;
        };
        self.mode = mode;
        self.query.clear();
        self.by_prefix = true;
        self.searching = false;
        if mode != Mode::Tools {
            return None;
        }
        let t = self.tools.as_mut()?;
        t.reset();
        self.ranker.forget();
        Some(t.state_job(&self.config.tools))
    }

    /// The query set as is, with no prefix jump (a built-in that types its own query: the emoji
    /// picker's `:` must stay the emoji prefix whatever the modes' prefixes are).
    pub fn set_query(&mut self, text: &str) {
        self.query = text.into();
        self.query_changed();
    }
}

#[cfg(test)]
mod tests;
