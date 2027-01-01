//! The pad's model: buffer, scroll, goal column, dirty and save-failure flags, the one-line message.
//!
//! Never: do I/O, panic or log; the glue tells it what happened.
//! See: docs/features/notes.md

use crate::edit::keys::NoteKey;
use crate::edit::motion::Motion;
use crate::edit::notes_outcome::NotesOutcome;
use crate::edit::palette::ActionMenuState;
use crate::edit::refusal::Refusal;
use crate::edit::sidebar::SidebarState;
use crate::edit::undo::{EditKind, Snapshot, UndoStack};
use crate::tabs::messages::{CONFIRM_CLOSE, READ_ONLY_CLOSE};
use crate::tabs::tab::Tab;
use crate::tabs::tab_move::TabMove;
use crate::text::box_at::new_box;
use crate::text::fit::Fit;
use crate::text::lines::locate;
use crate::text::lists;
use crate::text::math;
use crate::text::pad::Pad;
use std::collections::BTreeSet;
use std::ops::Range;

mod boxes;
mod clipboard;
pub mod find;
pub mod fold;
mod lines_edit;
mod modes;
mod moves;

#[cfg(test)]
mod tests;

pub use find::Find;

/// Wrap width and rows before the first `set_area` (the default box: 60 columns, 14 text rows).
const DEFAULT_WIDTH: u16 = 55;
const DEFAULT_ROWS: usize = 14;

pub struct Notes {
    pub pad: Pad,
    top: usize,
    /// The column vertical moves aim for; kept across them, reset by any other key.
    goal: Option<u16>,
    pub dirty: bool,
    pub read_only: Option<Refusal>,
    /// What a key on a refused pad says: why, naming its file.
    refusal: Option<String>,
    pub save_failed: bool,
    message: Option<String>,
    /// Ctrl+W asked `close this tab?`: the next Ctrl+W answers yes, any other key no.
    confirm_close: bool,
    /// Active in-pad search bar (`Ctrl+F`).
    find: Option<Find>,
    /// Bounded in-memory undo/redo stack for this pad; dropped on close or tab switch.
    undo: UndoStack,
    /// Collapsed heading logical line indices (view-only, cleared on edits or close).
    folded: BTreeSet<usize>,
    /// Collapsible notebook sidebar view state (dropped on close).
    pub sidebar: SidebarState,
    /// Contextual actions palette (`Ctrl+K`) overlay state.
    pub palette: Option<ActionMenuState>,
    width: u16,
    rows: usize,
}

impl Notes {
    /// A pad on tab 1's `text`: `new_for` its file. Production opens through `new_for`; the tests of
    /// the pad and of its glue, which is another crate's, open through this (the `testing` feature).
    #[cfg(any(test, feature = "testing"))]
    pub fn new(text: String, read_only: Option<Refusal>) -> Notes {
        Notes::new_for(text, read_only, crate::tabs::files::FIRST)
    }

    /// A pad on `text`, the caret at its end and scrolled to it; a refused `file` says why on the help
    /// row from the start.
    pub fn new_for(text: String, read_only: Option<Refusal>, file: &str) -> Notes {
        let refusal = read_only.map(|r| r.message(file));
        let mut n = Notes {
            pad: Pad::new(text),
            top: 0,
            goal: None,
            dirty: false,
            read_only,
            message: refusal.clone(),
            confirm_close: false,
            find: None,
            undo: UndoStack::new(),
            folded: BTreeSet::new(),
            sidebar: SidebarState::default(),
            palette: None,
            refusal,
            save_failed: false,
            width: DEFAULT_WIDTH,
            rows: DEFAULT_ROWS,
        };
        n.follow_caret();
        n
    }

    /// The wrap width and the number of text rows; keeps the caret visible. Contract: `width` must
    /// equal `view::wrap_width(layout)`, or the model wraps differently from what is drawn.
    pub fn set_area(&mut self, width: u16, rows: usize) {
        self.width = width.max(1);
        self.rows = rows.max(1);
        self.follow_caret();
    }

    pub fn top(&self) -> usize {
        self.top
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Drops the close question (a switch, a click, the pad closing).
    pub fn cancel_confirm(&mut self) -> bool {
        let asked = std::mem::take(&mut self.confirm_close);
        if asked {
            self.message = None;
        }
        asked
    }

    pub fn show_message(&mut self, m: String) {
        self.message = Some(m);
    }

    /// Appends cleaned `raw` at the end of the pad, moving the caret there (`--notes-append`).
    /// Refused when the pad is read only, empty after cleaning, or past `CAP`.
    pub fn append(&mut self, raw: &str) -> Result<(), crate::disk::append::AppendError> {
        if let Some(msg) = &self.refusal {
            return Err(crate::disk::append::AppendError::ReadOnly(msg.clone()));
        }
        let before = self.snap();
        let combined = crate::disk::append::append_text(self.pad.text(), raw)?;
        self.unfold_all();
        self.pad = Pad::new(combined);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.confirm_close = false;
        self.find = None;
        self.message = None;
        self.goal = None;
        self.follow_caret();
        Ok(())
    }

    pub(super) fn snap(&self) -> Snapshot {
        let (text, caret, anchor) = self.pad.snapshot();
        Snapshot { text, caret, anchor }
    }

    fn undo(&mut self) -> NotesOutcome {
        let Some(prev) = self.undo.undo(self.snap()) else { return NotesOutcome::Nothing };
        self.unfold_all();
        self.pad.restore(prev.text, prev.caret, prev.anchor);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    fn redo(&mut self) -> NotesOutcome {
        let Some(next) = self.undo.redo(self.snap()) else { return NotesOutcome::Nothing };
        self.unfold_all();
        self.pad.restore(next.text, next.caret, next.anchor);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// `Ctrl+Shift+S`: stably moves checked checklist items to the bottom of each checklist block.
    fn sort_checked(&mut self) -> NotesOutcome {
        let Some(sorted) = lists::sort_checked(self.pad.text()) else {
            return NotesOutcome::Nothing;
        };
        let before = self.snap();
        self.unfold_all();
        let caret = self.pad.caret().min(sorted.len());
        self.pad.restore(sorted, caret, None);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// `Ctrl+=`: evaluates the mathematical expression on the current line (using any local
    /// variable definitions above it) and writes `= <result>` inline.
    fn eval_math(&mut self) -> NotesOutcome {
        let Some((range, replacement)) = math::evaluate_line(self.pad.text(), self.pad.caret()) else {
            return NotesOutcome::Nothing;
        };
        self.splice_whole(range, &replacement)
    }

    /// The title row's word: read only beats not saved beats edited beats saved.
    pub fn status(&self) -> &'static str {
        if self.read_only.is_some() {
            "read only"
        } else if self.save_failed {
            "not saved"
        } else if self.dirty {
            "edited"
        } else {
            "saved"
        }
    }

    /// Scrolls so the caret's row is in `[top, top + rows)`.
    fn follow_caret(&mut self) {
        self.unfold_containing(self.pad.caret());
        let ls = self.visible_lines(self.width);
        let (row, _) = locate(self.pad.text(), &ls, self.pad.caret());

        self.top = self.top.min(ls.len().saturating_sub(self.rows));
        if row < self.top {
            self.top = row;
        } else if row >= self.top + self.rows {
            self.top = row + 1 - self.rows;
        }
    }

    fn refuse(&mut self) -> NotesOutcome {
        self.message = self.refusal.clone();
        NotesOutcome::Redraw
    }

    /// Redraw after an edit that may have changed the text (`before`: its length and whether a
    /// selection was replaced); sets `dirty` when it did.
    fn edited(&mut self, before: usize, had_selection: bool, fit: Option<Fit>) -> NotesOutcome {
        let changed = had_selection || self.pad.text().len() != before;
        if changed {
            self.dirty = true;
        }
        if fit == Some(Fit::Cut) {
            self.message = Some("the pad is full (64 KiB)".to_string());
        }
        self.follow_caret();
        if changed || self.message.is_some() { NotesOutcome::Redraw } else { NotesOutcome::Nothing }
    }

    fn show_full(&mut self) {
        self.message = Some("the pad is full (64 KiB)".to_string());
    }

    /// A whole-or-nothing replacement as an edit: refused, the full-pad message says so.
    fn splice_whole(&mut self, range: Range<usize>, with: &str) -> NotesOutcome {
        let before = self.snap();
        if self.pad.replace_whole(range, with) {
            self.unfold_all();
            if self.pad.text() != before.text {
                self.undo.record(before, EditKind::Boundary);
            }
            self.dirty = true;
        } else {
            self.show_full();
        }
        self.follow_caret();
        NotesOutcome::Redraw
    }

    fn insert(&mut self, s: &str) -> NotesOutcome {
        self.insert_with_kind(s, EditKind::Boundary)
    }

    pub(super) fn insert_with_kind(&mut self, s: &str, kind: EditKind) -> NotesOutcome {
        let before_snap = self.snap();
        let before = self.pad.text().len();
        let had = self.pad.selection().is_some();
        let fit = self.pad.insert(s);
        if self.pad.text() != before_snap.text {
            self.unfold_all();
            self.undo.record(before_snap, kind);
        }
        self.edited(before, had, Some(fit))
    }

    pub fn key(&mut self, k: NoteKey) -> NotesOutcome {
        self.key_with_tabs(k, &[], false)
    }

    /// Processes one key with read-only access to the tab slice for sidebar search/filtering and
    /// contextual palette items.
    pub fn key_with_tabs(&mut self, k: NoteKey, tabs: &[Tab], current_pinned: bool) -> NotesOutcome {
        let had_message = self.message.take().is_some();
        let confirming = std::mem::take(&mut self.confirm_close);
        let out = self.apply(k, confirming, tabs, current_pinned);
        match (out, had_message) {
            (NotesOutcome::Nothing, true) => NotesOutcome::Redraw,
            (out, _) => out,
        }
    }

    fn apply(&mut self, k: NoteKey, confirming: bool, tabs: &[Tab], current_pinned: bool) -> NotesOutcome {
        let vertical = matches!(k, NoteKey::Move { to: Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown, .. });
        if !vertical {
            self.goal = None;
        }
        if self.palette.is_some() {
            return self.key_in_palette(k, current_pinned);
        }
        if self.sidebar.open && self.sidebar.focused {
            return self.key_in_sidebar(k, tabs);
        }
        if self.find.is_some() {
            match k {
                NoteKey::ActionMenu => return self.toggle_palette(),
                NoteKey::ToggleSidebar => {
                    self.find = None;
                    return self.toggle_sidebar();
                }
                NoteKey::GlobalSearch => return self.open_global_search(),
                NoteKey::PinTab => return NotesOutcome::Tabs(TabMove::Pin),
                _ => return self.key_in_find(k, confirming),
            }
        }
        match k {
            NoteKey::Escape if confirming => NotesOutcome::Redraw,
            NoteKey::Escape => NotesOutcome::Close,
            NoteKey::ActionMenu => self.toggle_palette(),
            NoteKey::ToggleSidebar => self.toggle_sidebar(),
            NoteKey::GlobalSearch => self.open_global_search(),
            NoteKey::PinTab => NotesOutcome::Tabs(TabMove::Pin),
            NoteKey::Find => self.open_find(),
            NoteKey::FindNext => self.step_selection(true),
            NoteKey::FindPrev => self.step_selection(false),
            NoteKey::NewTab => NotesOutcome::Tabs(TabMove::New),
            NoteKey::ReopenTab => NotesOutcome::Tabs(TabMove::Reopen),
            NoteKey::NextTab => NotesOutcome::Tabs(TabMove::Next),
            NoteKey::PrevTab => NotesOutcome::Tabs(TabMove::Prev),
            NoteKey::Jump(n) => NotesOutcome::Tabs(TabMove::Jump(n)),
            NoteKey::CloseTab => self.close_tab(confirming),
            NoteKey::Move { to, extend } => {
                self.undo.break_group();
                self.motion(to, extend);
                self.follow_caret();
                NotesOutcome::Redraw
            }
            NoteKey::SelectAll => {
                self.undo.break_group();
                self.pad.select_all();
                self.follow_caret();
                NotesOutcome::Redraw
            }
            NoteKey::Copy | NoteKey::Cut => self.copy(k == NoteKey::Cut),
            NoteKey::ToggleFold => self.toggle_fold(),
            NoteKey::FollowLink => self.follow_link(),
            NoteKey::Paste if self.read_only.is_some() => self.refuse(),
            NoteKey::Paste => NotesOutcome::Paste,
            _ if self.read_only.is_some() => self.refuse(),
            NoteKey::Undo => self.undo(),
            NoteKey::Redo => self.redo(),
            NoteKey::SortChecked => self.sort_checked(),
            NoteKey::EvalMath => self.eval_math(),
            NoteKey::Tick => {
                let out = self.toggle_line(self.pad.caret());
                self.follow_caret();
                out
            }
            NoteKey::Char(' ') if self.brackets_before_caret() => {
                self.splice_whole(self.pad.caret().saturating_sub(2)..self.pad.caret(), &new_box())
            }
            NoteKey::Char(c) => {
                let kind = if c == ' ' || self.pad.selection().is_some() { EditKind::Boundary } else { EditKind::Typing };
                self.insert_with_kind(c.encode_utf8(&mut [0; 4]), kind)
            }
            NoteKey::Enter => self.enter(),
            NoteKey::Tab => self.indent_or_tab(),
            NoteKey::Unindent => self.unindent(),
            NoteKey::MoveLineUp => self.move_lines(true),
            NoteKey::MoveLineDown => self.move_lines(false),
            NoteKey::DeleteLine => self.delete_line(),
            NoteKey::Backspace => self.delete_with(Pad::backspace, EditKind::Deleting),
            NoteKey::Delete => self.delete_with(Pad::delete, EditKind::Deleting),
            NoteKey::WordBackspace => self.delete_with(Pad::delete_word_back, EditKind::Boundary),
            NoteKey::WordDelete => self.delete_with(Pad::delete_word_forward, EditKind::Boundary),
        }
    }

    /// Ctrl+W: an empty tab or the second press closes; a read-only tab never; else it asks.
    fn close_tab(&mut self, confirming: bool) -> NotesOutcome {
        if self.read_only.is_some() {
            self.message = Some(READ_ONLY_CLOSE.to_string());
            NotesOutcome::Redraw
        } else if confirming || self.pad.text().is_empty() {
            NotesOutcome::Tabs(TabMove::Close)
        } else {
            self.confirm_close = true;
            self.message = Some(CONFIRM_CLOSE.to_string());
            NotesOutcome::Redraw
        }
    }

    fn delete_with(&mut self, f: fn(&mut Pad) -> bool, kind: EditKind) -> NotesOutcome {
        let before = self.snap();
        let kind = if self.pad.selection().is_some() { EditKind::Boundary } else { kind };
        if f(&mut self.pad) {
            self.unfold_all();
            self.undo.record(before, kind);
            self.dirty = true;
            self.follow_caret();
            NotesOutcome::Redraw
        } else {
            NotesOutcome::Nothing
        }
    }
}
