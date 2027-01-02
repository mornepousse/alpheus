//! The key rules: `key`, held keys, what one key does in each mode, the prefix a typed query completes.

use super::*;

impl Launcher {
    pub fn key(&mut self, k: Key) -> Outcome {
        self.key_repeat(k, false)
    }

    /// History entry `i` may be typed: `type` is set and it holds no line break (typed into a
    /// terminal, one is an Enter).
    pub(crate) fn clip_types(&self, i: usize) -> bool {
        self.config.type_argv.is_some() && self.clips.get(i).is_some_and(|c| !c.line_break)
    }

    /// `key`, told whether it is an auto-repeat (`ignores_held`: what a held key does not do).
    pub fn key_repeat(&mut self, k: Key, repeat: bool) -> Outcome {
        // Shift+Enter is Enter on every row but those that can type: a symbol's, a snippet's, and a
        // one-line clipboard entry's when `type` is set.
        let types = match self.selected_hit().map(|h| h.source) {
            Some(Source::Symbol(_) | Source::Snippet(_)) => true,
            Some(Source::Clip(i)) => self.clip_types(i),
            _ => false,
        };
        let k = if k == Key::ShiftEnter && !types { Key::Enter } else { k };
        if repeat && self.ignores_held(k) {
            self.at = None;
            return Outcome::Nothing;
        }
        if !repeat {
            self.acted = None;
        }
        // Whether this key took something off the screen: it is redrawn even if the key does nothing else.
        let mut dismissed = self.message.take().is_some();
        // Any key but Enter cancels the Clear question.
        if k != Key::Enter {
            dismissed |= self.clear_asked.take().is_some();
        }
        // The kill list's question is answered by Enter or asked again by Ctrl+Enter; any other key ends it.
        if !matches!(k, Key::Enter | Key::CtrlEnter) {
            dismissed |= self.proc_ask.take().is_some();
        }
        // Any key but Enter cancels a Tools question.
        let cancelled_tool = k != Key::Enter && self.tools.as_mut().is_some_and(ToolsState::cancel);
        dismissed |= cancelled_tool;
        // A letter that cancels a question at the panel's root does only that: pressing a confirm
        // tool's letter twice never runs it, nor asks again at once.
        if cancelled_tool && matches!(k, Key::Char(_)) && self.letters_live() {
            self.at = None;
            return Outcome::Redraw;
        }
        let o = self.apply(k);
        self.at = None;
        if dismissed && o == Outcome::Nothing { Outcome::Redraw } else { o }
    }

    /// Whether the auto-repeat of `k` does nothing here: like the power menu, a held key repeats only
    /// to move.
    fn ignores_held(&self, k: Key) -> bool {
        match k {
            // In the Tools menu Enter neither drills, runs nor asks, so a key held past the box's
            // closing never acts in what it opened.
            Key::Enter if self.mode == Mode::Tools => true,
            // A letter held at the panel's root: one press, one tool (and no typed run of it), even
            // once that press opened a level, a prompt or the search.
            Key::Char(_) => self.mode == Mode::Tools && (self.letters_live() || self.acted == Some(k)),
            Key::Enter | Key::CtrlEnter | Key::Delete => {
                let hit = self.selected_hit().map(|h| h.source);
                match k {
                    // A held key never signals a process: one press, one signal.
                    _ if matches!(hit, Some(Source::Proc(_))) => true,
                    // In the recall sheet a held Delete forgets one query, not the list.
                    Key::Delete if self.recall.is_some() => true,
                    Key::Enter => matches!(hit, Some(Source::ClipClear)),
                    // A history row: its pin, its deletion and Clear.
                    _ => matches!(hit, Some(Source::Clip(_) | Source::ClipClear)),
                }
            }
            _ => false,
        }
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

    /// Shift+Enter, Ctrl+C and Ctrl+Shift+C mean something on a symbol or snippet row only
    /// (`key_repeat` has already read Shift+Enter as Enter anywhere else): Shift+Enter types when
    /// `type` is set, the two others copy.
    fn symbol_key(&self, k: Key) -> Outcome {
        match self.selected_hit().map(|h| h.source) {
            Some(Source::Symbol(row)) if k == Key::ShiftEnter => self.symbol_typed(row),
            Some(Source::Symbol(row)) => self.symbol(row, false),
            Some(Source::Snippet(i)) if k == Key::ShiftEnter => self.snippet_typed(i),
            Some(Source::Snippet(i)) => self.snippet(i),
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
