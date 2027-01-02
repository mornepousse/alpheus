//! The recent files' part of the model: whether the Files tab and `~` jump exist for this open.

use super::*;
use crate::files::action_row::{key_action, row_actions};
use crate::files::row_action::RowAction;
use crate::state::clip_act::ClipAct;
use alpheus_launcher_kit::files::file_kind::FileKind;

/// `text` for the clipboard, never recorded; nothing when the row is gone.
fn copy_of(text: Option<String>) -> Outcome {
    text.map_or(Outcome::Nothing, |text| Outcome::Activate(Activation::Copy { text, record: None }))
}

/// Ctrl+R's sheet: the kept searches (newest first), what was typed to narrow them, the one picked.
/// The launcher's own query waits untouched under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recall {
    rows: Vec<String>,
    pub filter: String,
    pub selected: usize,
}

impl Recall {
    /// The rows holding the filter, case-insensitively.
    pub fn shown(&self) -> Vec<&str> {
        let f = self.filter.to_lowercase();
        self.rows.iter().map(String::as_str).filter(|r| f.is_empty() || r.to_lowercase().contains(&f)).collect()
    }
}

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

    /// A key a file or symbol row takes as an action (`action_row::key_action`), Ctrl+K's list and the
    /// keys of the list while it is open: its outcome, `None` when the row does not take the key.
    pub(super) fn apply_files(&mut self, k: Key) -> Option<Outcome> {
        if self.recall.is_some() {
            return Some(self.apply_recall(k));
        }
        if k == Key::CtrlR && self.origin == Origin::Apps && crate::state::queries::keeps::tab_keeps(self.mode) {
            return Some(self.ctrl_r());
        }
        if self.action_list.is_some() {
            return Some(self.apply_list(k));
        }
        if let Some(o) = self.preview_key(k) {
            return Some(o);
        }
        let source = self.selected_hit()?.source;
        if !matches!(source, Source::File(_) | Source::Symbol(_) | Source::Clip(_) | Source::App(_) | Source::Window(_)) {
            return None;
        }
        if k == Key::CtrlK {
            return Some(self.open_list(source));
        }
        // An app's or window's keys keep their own rules (the card's picked action, the switcher):
        // only the list is new.
        if matches!(source, Source::App(_) | Source::Window(_)) {
            return None;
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
            (Source::Symbol(row), RowAction::SymbolType) if self.config.type_argv.is_some() => self.symbol_typed(row),
            (Source::Clip(i), RowAction::ClipCopy) => {
                self.clips.get(i).map_or(Outcome::Nothing, |c| Outcome::Activate(Activation::Clip { id: c.id }))
            }
            (Source::Clip(i), RowAction::ClipToNotes) => {
                self.clips.get(i).map_or(Outcome::Nothing, |c| Outcome::Activate(Activation::ClipToNotes { id: c.id }))
            }
            (Source::Clip(i), RowAction::ClipType) => self.clip_run(i, ClipAct::Type),
            (Source::Clip(i), RowAction::ClipCopyLine) => self.clip_run(i, ClipAct::CopyLine),
            (Source::Clip(i), RowAction::ClipOpenUrl) => self.clip_run(i, ClipAct::OpenUrl),
            (Source::Clip(i), RowAction::ClipOpenFolder) => self.clip_run(i, ClipAct::OpenFolder),
            (Source::App(index), RowAction::AppOpen) => Outcome::Activate(Activation::App { index, action: None }),
            (Source::App(index), RowAction::AppDesktop(n)) => Outcome::Activate(Activation::App { index, action: Some(n) }),
            (Source::App(index), RowAction::AppTerminal) => Outcome::Activate(Activation::AppTerminal { index }),
            (Source::App(index), RowAction::AppCopyExec) => {
                let exec = self.catalog.as_ref().and_then(|c| c.apps.get(index)).map(|e| e.exec.clone());
                copy_of(exec)
            }
            (Source::Window(i), RowAction::WindowFocus) => Outcome::Activate(Activation::Window(i)),
            (Source::Window(i), RowAction::WindowCopyClass) => copy_of(self.windows.get(i).map(|w| w.class.clone())),
            (Source::Window(i), RowAction::WindowCopyTitle) => copy_of(self.windows.get(i).map(|w| w.title.clone())),
            _ => Outcome::Nothing,
        }
    }

    fn clip_run(&self, i: usize, act: ClipAct) -> Outcome {
        self.clips.get(i).map_or(Outcome::Nothing, |c| Outcome::Activate(Activation::ClipRun { id: c.id, act }))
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
            RowAction::Preview => return self.toggle_preview(),
            _ => return Outcome::Nothing,
        };
        if gone && matches!(action, FileAction::Open | FileAction::OpenFolder) {
            self.show_message("the file is gone".into());
            return Outcome::Redraw;
        }
        Outcome::Activate(Activation::File { index, action })
    }

    /// Ctrl+Space and Esc of Quick Look: Ctrl+Space turns it off wherever it is on, and on from a
    /// file row; Esc turns it off and leaves the box open. `None` for any other key.
    fn preview_key(&mut self, k: Key) -> Option<Outcome> {
        let on = self.preview.as_ref().is_some_and(|p| p.on);
        match k {
            Key::CtrlSpace if on || self.on_a_previewable_file() => Some(self.toggle_preview()),
            Key::Escape if on => Some(self.toggle_preview()),
            _ => None,
        }
    }

    /// The selected row is a recent file that is not a folder.
    fn on_a_previewable_file(&self) -> bool {
        self.selected_file().is_some()
    }

    /// The selected row's recent file and its index, when it is not a folder: a folder keeps its
    /// own card and actions while Quick Look is on, and is never loaded.
    fn selected_file(&self) -> Option<(usize, &RecentFile)> {
        let Some(Source::File(i)) = self.selected_hit().map(|h| h.source) else { return None };
        self.recent.as_ref()?.get(i).filter(|f| f.kind == FileKind::File).map(|f| (i, f))
    }

    /// Turns Quick Look on from a file row, off from anywhere; off drops everything it loaded.
    pub fn toggle_preview(&mut self) -> Outcome {
        if self.preview.take().is_some_and(|p| p.on) {
            return Outcome::Redraw;
        }
        if !self.on_a_previewable_file() {
            return Outcome::Nothing;
        }
        self.preview = Some(PreviewState { on: true, loaded: None, generation: 0 });
        Outcome::Redraw
    }

    /// The recent-list index of the file the pane must show, when it is on and that file is not the
    /// one loaded: the host loads it (`files::preview::loader::sync`).
    pub fn preview_wants(&self) -> Option<usize> {
        let state = self.preview.as_ref().filter(|p| p.on)?;
        let (i, file) = self.selected_file()?;
        (state.loaded.as_ref().map(|(p, _)| p) != Some(&file.path)).then_some(i)
    }

    /// The loaded file's content, loaded for the selected row only.
    pub fn set_preview(&mut self, path: String, c: PreviewContent) {
        if let Some(p) = self.preview.as_mut().filter(|p| p.on) {
            p.loaded = Some((path, c));
        }
    }

    /// What the pane shows: the content loaded for the selected file row.
    pub fn preview(&self) -> Option<&PreviewContent> {
        let state = self.preview.as_ref().filter(|p| p.on)?;
        let (_, file) = self.selected_file()?;
        state.loaded.as_ref().filter(|(p, _)| *p == file.path).map(|(_, c)| c)
    }

    /// The shown thumbnail's file and the request that loaded it: the draw skips an unchanged frame
    /// only while this is unchanged too (the rows do not carry the pixels).
    pub fn thumbnail_id(&self) -> Option<(&str, u64)> {
        let state = self.preview.as_ref()?;
        match self.preview()? {
            PreviewContent::Thumb(_) => state.loaded.as_ref().map(|(p, _)| (p.as_str(), state.generation)),
            _ => None,
        }
    }

    /// The selection left the loaded file: its content is freed (the pane stays on).
    pub fn release_preview_content(&mut self) {
        if self.preview().is_none()
            && let Some(p) = self.preview.as_mut()
        {
            p.loaded = None;
        }
    }

    /// The modes row of this open (`Mode::cycle`).
    pub fn cycle(&self) -> &'static [Mode] {
        Mode::cycle(self.files_on())
    }
}

/// Ctrl+R's sheet of recent searches.
impl Launcher {
    /// Whether the search that ends in `a` is kept (`queries::keeps`): never with the history off.
    pub fn keeps_query(&self, a: &Activation) -> bool {
        self.queries_path.is_some()
            && !self.starts_with_prefix()
            && crate::state::queries::keeps::keeps(
                &self.query,
                self.mode,
                self.by_prefix,
                self.origin,
                self.selected_hit().map(|h| h.source),
                a,
                self.prefixed().is_some(),
            )
    }

    /// Whether the query starts with a launcher prefix, built in or configured, turned on or not
    /// (`?` `/` `~` `:` `$` `"` `=` `;`, and each non-empty configured one): never recorded, so a
    /// prefix switched off later cannot leave typed text behind.
    fn starts_with_prefix(&self) -> bool {
        let p = &self.config.prefixes;
        self.query.starts_with(['?', '/', '~', ':', '$', '"', '=', ';'])
            || [&p.commands, &p.windows, &p.tools, &p.files].into_iter().any(|f| !f.is_empty() && self.query.starts_with(f.as_str()))
    }

    /// Ctrl+R: the host reads the kept searches; with the history off, a line says so.
    fn ctrl_r(&mut self) -> Outcome {
        if self.queries_path.is_none() {
            self.show_message("search history is off".into());
            return Outcome::Redraw;
        }
        Outcome::Recall
    }

    /// The sheet of `rows` (newest first), the picked one on top; the query stays as it is.
    pub fn open_recall(&mut self, rows: Vec<String>) {
        self.action_list = None;
        self.recall = Some(Recall { rows, filter: String::new(), selected: 0 });
    }

    /// A key while the sheet is open: typing filters, Enter uses the row, Delete forgets it, Esc and
    /// Ctrl+R go back; no other key does anything.
    fn apply_recall(&mut self, k: Key) -> Outcome {
        let Some(r) = self.recall.as_mut() else { return Outcome::Nothing };
        let count = r.shown().len();
        match k {
            // The filter is typed text too: it stops at the longest query kept.
            Key::Char(c) if r.filter.len() + c.len_utf8() <= crate::state::queries::QUERY_MAX => {
                r.filter.push(c);
                r.selected = 0;
            }
            Key::Backspace if r.filter.pop().is_some() => r.selected = 0,
            Key::CtrlU if !r.filter.is_empty() => {
                r.filter.clear();
                r.selected = 0;
            }
            Key::Up | Key::CtrlP if r.selected > 0 => r.selected -= 1,
            Key::Down | Key::CtrlN if r.selected + 1 < count => r.selected += 1,
            Key::Enter => return self.recall_pick(),
            Key::Delete => {
                let Some(q) = r.shown().get(r.selected).map(|q| (*q).to_string()) else { return Outcome::Nothing };
                r.rows.retain(|x| *x != q);
                r.selected = r.selected.min(r.shown().len().saturating_sub(1));
                return Outcome::ForgetQuery(q);
            }
            Key::Escape | Key::CtrlR => {
                self.recall = None;
            }
            _ => return Outcome::Nothing,
        }
        Outcome::Redraw
    }

    /// Enter or a click: the picked row becomes the query, the results are ranked again, nothing runs.
    fn recall_pick(&mut self) -> Outcome {
        let Some(r) = self.recall.take() else { return Outcome::Nothing };
        let Some(q) = r.shown().get(r.selected).map(|q| (*q).to_string()) else {
            self.recall = Some(r);
            return Outcome::Nothing;
        };
        self.query = q;
        self.query_changed()
    }

    /// A click on row `index` of the sheet.
    pub(super) fn recall_click(&mut self, index: usize) -> Outcome {
        if let Some(r) = self.recall.as_mut() {
            r.selected = index;
        }
        self.recall_pick()
    }
}
