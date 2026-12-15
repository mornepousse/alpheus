//! The recent files' part of the model: whether the Files tab and `~` jump exist for this open.

use super::*;
use crate::features::launcher::actions::{RowAction, key_action, row_actions};

impl Launcher {
    /// The recent files are offered: the app launcher only (never a script, the calculator, the
    /// history, the Tools menu or the switcher), with `recent_files` above 0.
    pub fn files_on(&self) -> bool {
        self.origin == Origin::Apps && self.config.files.on()
    }

    /// The recent files, the open's own delivery: refilters, keeping the selection by identity like
    /// `set_catalog` (back on top unless the user moved).
    pub fn set_recent(&mut self, files: Vec<RecentFile>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.recent = Some(files);
        self.refilter_keeping(kept);
    }

    /// A key a file or symbol row takes as an action (`actions::key_action`), Ctrl+K's list and the
    /// keys of the list while it is open: its outcome, `None` when the row does not take the key.
    pub(super) fn apply_files(&mut self, k: Key) -> Option<Outcome> {
        if self.action_list.is_some() {
            return Some(self.apply_list(k));
        }
        let source = self.selected_hit()?.source;
        if !matches!(source, Source::File(_) | Source::Symbol(_)) {
            return None;
        }
        if k == Key::CtrlK {
            return Some(self.open_list(source));
        }
        let Some(action) = key_action(k, source, self) else {
            return matches!(source, Source::File(_) if matches!(k, Key::Alt(_) | Key::CtrlC | Key::CtrlShiftC))
                .then_some(Outcome::Nothing);
        };
        Some(self.run_row(source, action))
    }

    /// Ctrl+K: the list of the row, picked on its first action; nothing when the row has none.
    fn open_list(&mut self, source: Source) -> Outcome {
        if row_actions(self, source).is_empty() {
            return Outcome::Nothing;
        }
        self.action_list = Some(ActionList { source, picked: 0 });
        Outcome::Redraw
    }

    /// A key while the list is open: it picks, runs, closes or is swallowed, never typed.
    fn apply_list(&mut self, k: Key) -> Outcome {
        let Some(list) = self.action_list else { return Outcome::Nothing };
        let last = row_actions(self, list.source).len().saturating_sub(1);
        let pick = |l: &mut Launcher, to: usize| {
            if to == list.picked {
                return Outcome::Nothing;
            }
            l.action_list = Some(ActionList { picked: to, ..list });
            Outcome::Redraw
        };
        match k {
            Key::Up | Key::CtrlP => pick(self, list.picked.saturating_sub(1)),
            Key::Down | Key::CtrlN => pick(self, (list.picked + 1).min(last)),
            Key::Escape | Key::CtrlK => {
                self.action_list = None;
                Outcome::Redraw
            }
            Key::Enter => {
                self.action_list = None;
                self.run_listed(list, list.picked)
            }
            _ => match key_action(k, list.source, self) {
                Some(action) => {
                    self.action_list = None;
                    self.run_row(list.source, action)
                }
                None => Outcome::Nothing,
            },
        }
    }

    /// The `n`th action of an open list (Enter on it, or a click): closes the list and runs it.
    pub(super) fn run_listed(&mut self, list: ActionList, n: usize) -> Outcome {
        self.action_list = None;
        let action = row_actions(self, list.source).get(n).map(|r| r.action);
        match action {
            Some(a) => self.run_row(list.source, a),
            None => Outcome::Redraw,
        }
    }

    /// `action` on the row `source`: a file's (`run_action`) or a symbol's, as Enter, Ctrl+Enter and
    /// Shift+Enter always ran them.
    fn run_row(&mut self, source: Source, action: RowAction) -> Outcome {
        match (source, action) {
            (Source::File(index), a) => self.run_action(index, a),
            (Source::Symbol(row), RowAction::SymbolCopy) => self.symbol(row, false),
            (Source::Symbol(row), RowAction::SymbolCopyName) => self.symbol(row, true),
            (Source::Symbol(row), RowAction::SymbolType) if !self.config.type_argv.is_empty() => self.symbol_typed(row),
            _ => Outcome::Nothing,
        }
    }

    /// `action` on the file `index` of the recent list. Opening a file that is gone says so.
    pub fn run_action(&mut self, index: usize, action: RowAction) -> Outcome {
        let gone = self.recent.as_ref().and_then(|r| r.get(index)).is_none_or(|f| f.missing);
        let action = match action {
            RowAction::Open => FileAction::Open,
            RowAction::OpenFolder => FileAction::OpenFolder,
            RowAction::CopyPath => FileAction::CopyPath,
            RowAction::CopyName => FileAction::CopyName,
            RowAction::User(n) => FileAction::User(usize::from(n)),
            _ => return Outcome::Nothing,
        };
        if gone && matches!(action, FileAction::Open | FileAction::OpenFolder) {
            self.show_message("the file is gone".into());
            return Outcome::Redraw;
        }
        Outcome::Activate(Activation::File { index, action })
    }

    /// The modes row of this open (`Mode::cycle`).
    pub fn cycle(&self) -> &'static [Mode] {
        Mode::cycle(self.files_on())
    }
}

#[cfg(test)]
mod tests;
