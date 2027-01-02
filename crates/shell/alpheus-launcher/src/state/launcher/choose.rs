//! Choosing: what Enter, Ctrl+Enter and a click activate, and the clipboard rows' pin, delete and clear.

use super::*;

impl Launcher {
    /// The query, when it is something to run through the shell.
    fn shell(&self, terminal: bool) -> Outcome {
        if self.query.trim().is_empty() {
            Outcome::Nothing
        } else {
            Outcome::Activate(Activation::Shell { text: self.query.clone(), terminal })
        }
    }

    /// Enter: opens an app, focuses a window, picks a dmenu line — and, for a command or typed
    /// shell text, runs it held open in the configured terminal (`terminal_hold`,
    /// 2026-10-05: the command's output stays on screen after it exits).
    pub(super) fn primary(&mut self) -> Outcome {
        let hit = self.selected_hit();
        match self.mode {
            Mode::Tools => self.tools_enter(),
            Mode::Processes => self.proc_enter(),
            Mode::Script => match hit {
                Some(Hit { source: Source::Line(i), .. }) => self.choose_line(i),
                _ if !self.query.is_empty() => Outcome::Activate(Activation::Choose { text: self.query.clone(), line: None }),
                _ => Outcome::Nothing,
            },
            Mode::Commands if hit.is_none() || self.query.contains(char::is_whitespace) => self.shell(true),
            _ => match hit.map(|h| h.source) {
                Some(Source::App(index)) => {
                    let pick = self.card_action();
                    Outcome::Activate(Activation::App { index, action: pick.checked_sub(1) })
                }
                Some(Source::Window(i)) => Outcome::Activate(Activation::Window(i)),
                Some(Source::Command(index)) => Outcome::Activate(Activation::Command { index, terminal: true }),
                Some(Source::Line(i)) => self.choose_line(i),
                Some(Source::Entry(i)) => Outcome::Activate(Activation::Entry(i)),
                Some(Source::Tool(i)) => self.tool_from_all(i),
                Some(Source::Calc) => self.copy(false),
                Some(Source::Timer) => self.start_timer(),
                Some(Source::Search) => self.search(),
                Some(Source::Symbol(row)) => self.symbol(row, false),
                Some(Source::Shell) => self.dollar(false),
                Some(Source::Clip(i)) => self.clips.get(i).map_or(Outcome::Nothing, |c| Outcome::Activate(Activation::Clip { id: c.id })),
                Some(Source::ClipClear) => self.clear(),
                Some(Source::Snippet(i)) => self.snippet(i),
                // A kill-list row exists only in `Mode::Processes`, handled above.
                // A file row's activations come with the file keys.
                Some(Source::Proc(_) | Source::File(_)) | None => Outcome::Nothing,
            },
        }
    }

    /// The `$` row: the text after the prefix, through `sh -c`, detached or held in the terminal.
    fn dollar(&self, terminal: bool) -> Outcome {
        match self.prefixed() {
            Some((Prefix::Shell, text)) if !text.is_empty() => Outcome::Activate(Activation::Shell { text: text.to_string(), terminal }),
            _ => Outcome::Nothing,
        }
    }

    /// The `?` row: the URL for the typed text (default search or matching `[search_shortcuts]`).
    fn search(&self) -> Outcome {
        let Some((Prefix::Search, text)) = self.prefixed() else { return Outcome::Nothing };
        let Some((_, template, query)) = resolve_search(&self.config.search, &self.config.search_shortcuts, text) else {
            return Outcome::Nothing;
        };
        Outcome::Activate(Activation::Open { url: search_url(template, query) })
    }

    /// A symbol row's copy: the symbol, or with `name` the name the row shows (the language that
    /// matched). No `copy` command copies nothing.
    pub(super) fn symbol(&self, row: Row, name: bool) -> Outcome {
        match symbols::lookup::shown(row) {
            Some(l) if self.config.copy.is_some() => Outcome::Activate(Activation::Copy {
                text: if name { l.name.to_string() } else { self.toned(row, l.symbol) },
                record: Some(symbol_key(l.symbol)),
            }),
            _ => Outcome::Nothing,
        }
    }

    /// The symbol with the configured skin tone, for a row that takes one (the English line says so:
    /// a French line carries no flags). The history keeps the neutral symbol.
    fn toned(&self, row: Row, symbol: &str) -> String {
        let capable = symbols::lookup::line(row).is_some_and(|l| l.tone);
        symbols::tone::with_tone(symbol, capable, self.config.skin_tone).into_owned()
    }

    /// Shift+Enter on a symbol row: typed when `type` is set (even with `copy` empty), else as Enter.
    pub(super) fn symbol_typed(&self, row: Row) -> Outcome {
        match symbols::lookup::shown(row) {
            Some(l) if self.config.type_argv.is_some() => {
                Outcome::Activate(Activation::Type { text: self.toned(row, l.symbol), record: symbol_key(l.symbol) })
            }
            _ => self.symbol(row, false),
        }
    }

    /// A snippet row's copy: the expanded text on the `copy` program's standard input, never
    /// recorded in `launcher-history`. No `copy` command copies nothing.
    pub(super) fn snippet(&self, i: usize) -> Outcome {
        match self.snippets.get(i) {
            Some(s) if self.config.copy.is_some() => Outcome::Activate(Activation::Copy { text: expand_now(&s.text), record: None }),
            _ => Outcome::Nothing,
        }
    }

    /// Shift+Enter on a snippet row: typed when `type` is set (even with `copy` empty), else as
    /// Enter. Never recorded in `launcher-history`.
    pub(super) fn snippet_typed(&self, i: usize) -> Outcome {
        match self.snippets.get(i) {
            Some(s) if self.config.type_argv.is_some() => {
                Outcome::Activate(Activation::Type { text: expand_now(&s.text), record: String::new() })
            }
            _ => self.snippet(i),
        }
    }

    /// The calculator row's copy: the result, or with `expression` the query and the result
    /// ("2+2 = 4"). An error answer, or no `copy` command, copies nothing.
    fn copy(&self, expression: bool) -> Outcome {
        match &self.calc {
            Some(Ok(answer)) if self.config.copy.is_some() => {
                let text = if expression { format!("{} = {}", self.query.trim(), answer.text) } else { answer.text.clone() };
                Outcome::Activate(Activation::Copy { text, record: None })
            }
            _ => Outcome::Nothing,
        }
    }

    /// The Clear row's Enter: the first asks `Clear? ⏎`, a second from 0.4 s on (never too late)
    /// clears (the rows the history keeps, pins, stay).
    fn clear(&mut self) -> Outcome {
        let now = self.at.unwrap_or_else(Instant::now);
        match self.clear_asked {
            None => {
                self.clear_asked = Some(now);
                Outcome::Redraw
            }
            Some(asked) if now.saturating_duration_since(asked) >= confirm::CONFIRM_AFTER => {
                self.clear_asked = None;
                self.clips.retain(|c| c.pinned);
                self.refilter();
                Outcome::Edit(ClipEdit::Clear)
            }
            Some(_) => Outcome::Nothing,
        }
    }

    /// Ctrl+Enter or a right click on row `i`: its pin flips here and in the history. The box
    /// stays open; an eleventh pin is refused.
    fn pin(&mut self, i: usize) -> Outcome {
        let pinned = self.clips.iter().filter(|c| c.pinned).count();
        let Some(row) = self.clips.get_mut(i) else { return Outcome::Nothing };
        if !row.pinned && pinned >= MAX_PINS {
            self.message = Some(format!("at most {MAX_PINS} pins"));
            return Outcome::Redraw;
        }
        row.pinned = !row.pinned;
        let id = row.id;
        // The history's order: a new pin heads the pinned group (most recently pinned first), an
        // unpinned row goes right behind it. The selection follows the row.
        let row = self.clips.remove(i);
        let to = if row.pinned { 0 } else { self.clips.iter().filter(|c| c.pinned).count() };
        self.clips.insert(to, row);
        self.rank();
        self.selected = self.results.iter().position(|h| h.source == Source::Clip(to)).unwrap_or(0);
        self.keep_visible();
        Outcome::Edit(ClipEdit::Pin(id))
    }

    /// Delete on a history row: the row goes here and in the history; the box stays open.
    pub(super) fn delete(&mut self) -> Outcome {
        let Some(Source::Clip(i)) = self.selected_hit().map(|h| h.source) else { return Outcome::Nothing };
        if i >= self.clips.len() {
            return Outcome::Nothing;
        }
        let id = self.clips.remove(i).id;
        self.reshape();
        Outcome::Edit(ClipEdit::Delete(id))
    }

    /// Re-ranks after the rows changed under the selection, which stays at its place (clamped).
    pub(super) fn reshape(&mut self) {
        self.rank();
        self.selected = self.selected.min(self.results.len().saturating_sub(1));
        self.keep_visible();
    }

    /// Line `i` of the client's (its position on stdin, whatever the ranking did).
    fn choose_line(&self, i: usize) -> Outcome {
        match self.lines.get(i) {
            Some(text) => Outcome::Activate(Activation::Choose { text: text.clone(), line: Some(i) }),
            None => Outcome::Nothing,
        }
    }

    fn start_timer(&self) -> Outcome {
        let ask = self.timer.clone();
        ask.map_or(Outcome::Nothing, |a| Outcome::Activate(Activation::Timer { secs: a.secs, label: a.label }))
    }

    /// The card's picked action of the selected row: 0 the main Exec, `n` the app's `n`th
    /// `.desktop` action. It belongs to the row it was picked on: another selection reads 0.
    pub fn card_action(&self) -> usize {
        let source = self.selected_hit().map(|h| h.source);
        self.card_pick.filter(|(s, _)| Some(*s) == source).map_or(0, |(_, n)| n)
    }

    /// ← and →: step the card's picked action, within an app's actions; nothing on any other row.
    pub(super) fn pick_action(&mut self, by: i32) -> Outcome {
        let Some(source @ Source::App(index)) = self.selected_hit().map(|h| h.source) else { return Outcome::Nothing };
        let last = self.catalog.as_ref().and_then(|c| c.apps.get(index)).map_or(0, |e| e.actions.len());
        let to = self.card_action().saturating_add_signed(by as isize).min(last);
        if to == self.card_action() {
            return Outcome::Nothing;
        }
        self.card_pick = Some((source, to));
        Outcome::Redraw
    }

    /// Ctrl+Enter: an app's first `.desktop` action (or its main Exec without one), a window as
    /// Enter — and, for a command or typed shell text, runs it detached with no terminal at all
    /// (2026-10-05).
    pub(super) fn secondary(&mut self) -> Outcome {
        let hit = self.selected_hit().map(|h| h.source);
        match (self.mode, hit) {
            // Ctrl+Enter and a right click do nothing in the Tools mode.
            (Mode::Tools, _) => Outcome::Nothing,
            (Mode::Processes, _) => self.proc_force_ask(),
            (Mode::Commands, Some(Source::Command(index))) if !self.query.contains(char::is_whitespace) => {
                Outcome::Activate(Activation::Command { index, terminal: false })
            }
            (Mode::Commands, _) => self.shell(false),
            (_, Some(Source::Shell)) => self.dollar(true),
            (_, Some(Source::Calc)) => self.copy(true),
            (_, Some(Source::Symbol(row))) => self.symbol(row, true),
            (_, Some(Source::Clip(i))) => self.pin(i),
            // Ctrl+Enter or a right click never confirms the question.
            (_, Some(Source::ClipClear)) => Outcome::Nothing,
            (_, Some(Source::App(index))) => {
                let action = self.app_has_actions(index).then_some(0);
                Outcome::Activate(Activation::App { index, action })
            }
            _ => self.primary(),
        }
    }

    /// Click on result `index` (absolute index into `results`): select then activate. Counts
    /// as navigation like `move_by` (2026-10-05): a later catalog/window update pins the
    /// clicked item by identity instead of landing back on top. Like `key`, turns a `Nothing`
    /// into a `Redraw` when it clears a message — otherwise the error line would linger after
    /// a click that already invalidated it.
    pub fn click(&mut self, index: usize, secondary: bool) -> Outcome {
        if self.recall.is_some() {
            return self.recall_click(index);
        }
        // The open list's lines are not the results: it has its own bound (`run_listed`). Only a
        // left click runs one; a right click does nothing and the list stays.
        if secondary && self.action_list.is_some() {
            return Outcome::Nothing;
        }
        if let Some(list) = self.action_list.take() {
            return self.run_listed(list, index);
        }
        if index >= self.results.len() {
            return Outcome::Nothing;
        }
        let had_message = self.message.take().is_some();
        let on_clear = matches!(self.results[index].source, Source::ClipClear);
        // Another row's click cancels the Clear question; the same row's is its answer (`ask`).
        let mut cancelled = !on_clear && self.clear_asked.take().is_some();
        // A right click on another row cancels a Tools question (a left click re-asks or runs:
        // `ToolsState::enter` replaces it); its own row's right click leaves it, like Ctrl+Enter
        // never confirming.
        if secondary && self.mode == Mode::Tools {
            let row = self.results[index].source;
            let own = matches!(row, Source::Tool(i) if self.tool_rows().get(i).is_some_and(|r| self.tools.as_ref().is_some_and(|t| t.asking(r.id))));
            cancelled |= !own && self.tools.as_mut().is_some_and(ToolsState::cancel);
        }
        self.moved = true;
        self.selected = index;
        self.keep_visible();
        // A click on a process only selects it: a signal is a key, never a stray click.
        if self.mode == Mode::Processes {
            self.at = None;
            self.proc_ask = None;
            self.proc_lost = false;
            return Outcome::Redraw;
        }
        let o = if secondary { self.secondary() } else { self.primary() };
        self.at = None;
        if (had_message || cancelled) && o == Outcome::Nothing { Outcome::Redraw } else { o }
    }

    pub fn click_mode(&mut self, m: Mode) -> Outcome {
        if m == Mode::Script {
            return Outcome::Nothing;
        }
        self.switch_mode(m)
    }

    /// Wheel: moves the selection by `rows`, clamped.
    pub fn scroll(&mut self, rows: i32) -> Outcome {
        // Any other input cancels the Clear question.
        let cancelled =
            self.clear_asked.take().is_some() | self.tools.as_mut().is_some_and(ToolsState::cancel) | self.proc_ask.take().is_some();
        let o = self.move_by(rows);
        if cancelled && o == Outcome::Nothing { Outcome::Redraw } else { o }
    }
}
