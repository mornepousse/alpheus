//! The pad's model: buffer, scroll, goal column, dirty and save-failure flags, the one-line message.
//!
//! Never: do I/O, panic or log; the glue tells it what happened.
//! See: docs/features/notes.md

use crate::features::notes::keys::{Motion, NoteKey};
use crate::features::notes::lines::{lines, locate, offset_at};
use crate::features::notes::marks::{box_of, line_around, new_box};
use crate::features::notes::tabs::{CONFIRM_CLOSE, READ_ONLY_CLOSE, TabMove};
use crate::features::notes::text::{Fit, Pad, TAB};
use alpheus_common::exec::MAX_INPUT;
use std::ops::Range;

/// Why a notes file is shown read only and never written: a file alpheus cannot take over safely is
/// never truncated by the pad's first save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    TooLarge,
    NotUtf8,
    NotOurs,
    Unreadable,
    /// Text `clean` would change (CRLF, a tab, a control: edited outside the pad): shown cleaned,
    /// never silently rewritten.
    NotClean,
}

impl Refusal {
    pub(super) fn word(self) -> &'static str {
        match self {
            Refusal::TooLarge => "is too large",
            Refusal::NotUtf8 => "is not UTF-8",
            Refusal::NotOurs => "is not ours",
            Refusal::Unreadable => "could not be read",
            Refusal::NotClean => "has tabs or control characters",
        }
    }

    /// The help row's message for a refused file.
    fn message(self, file: &str) -> String {
        format!("read only: {file} {}", self.word())
    }
}

/// What the glue does after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotesOutcome {
    Nothing,
    Redraw,
    Close,
    /// Run the copy command on `text`; `cut`: remove the selection once it started.
    Copy {
        text: String,
        cut: bool,
    },
    /// Read the clipboard and hand the text back through `paste`.
    Paste,
    /// A tab key: the glue moves, opens or closes a tab.
    Tabs(TabMove),
}

/// Wrap width and rows before the first `set_area` (the default box: 60 columns, 14 text rows).
const DEFAULT_WIDTH: u16 = 55;
const DEFAULT_ROWS: usize = 14;

pub(super) struct Notes {
    pub(super) pad: Pad,
    top: usize,
    /// The column vertical moves aim for; kept across them, reset by any other key.
    goal: Option<u16>,
    pub(super) dirty: bool,
    pub(super) read_only: Option<Refusal>,
    /// What a key on a refused pad says: why, naming its file.
    refusal: Option<String>,
    pub(super) save_failed: bool,
    message: Option<String>,
    /// Ctrl+W asked `close this tab?`: the next Ctrl+W answers yes, any other key no.
    confirm_close: bool,
    width: u16,
    rows: usize,
}

impl Notes {
    /// A pad on tab 1's `text`: `new_for` its file. Production opens through `new_for`.
    #[cfg(test)]
    pub(super) fn new(text: String, read_only: Option<Refusal>) -> Notes {
        Notes::new_for(text, read_only, crate::features::notes::tabs::FIRST)
    }

    /// A pad on `text`, the caret at its end and scrolled to it; a refused `file` says why on the help
    /// row from the start.
    pub(super) fn new_for(text: String, read_only: Option<Refusal>, file: &str) -> Notes {
        let refusal = read_only.map(|r| r.message(file));
        let mut n = Notes {
            pad: Pad::new(text),
            top: 0,
            goal: None,
            dirty: false,
            read_only,
            message: refusal.clone(),
            confirm_close: false,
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
    pub(super) fn set_area(&mut self, width: u16, rows: usize) {
        self.width = width.max(1);
        self.rows = rows.max(1);
        self.follow_caret();
    }

    pub(super) fn top(&self) -> usize {
        self.top
    }

    pub(super) fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Drops the close question (a switch, a click, the pad closing).
    pub(super) fn cancel_confirm(&mut self) -> bool {
        let asked = std::mem::take(&mut self.confirm_close);
        if asked {
            self.message = None;
        }
        asked
    }

    pub(super) fn show_message(&mut self, m: String) {
        self.message = Some(m);
    }

    /// The title row's word: read only beats not saved beats edited beats saved.
    pub(super) fn status(&self) -> &'static str {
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
        let ls = lines(self.pad.text(), self.width);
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

    /// Flips the box of the line holding `at` (`X` unticks), or opens one after the indent; the
    /// caret and the selection keep their place in the text.
    fn toggle_line(&mut self, at: usize) -> NotesOutcome {
        let range = line_around(self.pad.text(), at);
        let line = self.pad.text().get(range.clone()).unwrap_or("");
        let done = match box_of(line) {
            Some(b) => self.pad.retype(range.start + b.start + 1, if b.ticked { ' ' } else { 'x' }),
            None => {
                let indent = line.len() - line.trim_start_matches(' ').len();
                self.pad.insert_keeping(range.start + indent, &new_box())
            }
        };
        if done {
            self.dirty = true;
        } else {
            self.show_full();
        }
        NotesOutcome::Redraw
    }

    /// A whole-or-nothing replacement as an edit: refused, the full-pad message says so.
    fn splice_whole(&mut self, range: Range<usize>, with: &str) -> NotesOutcome {
        if self.pad.replace_whole(range, with) {
            self.dirty = true;
        } else {
            self.show_full();
        }
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// No selection, and only spaces then `[]` stand between the line's start and the caret.
    fn brackets_before_caret(&self) -> bool {
        let at = self.pad.caret();
        let start = line_around(self.pad.text(), at).start;
        self.pad.selection().is_none()
            && self.pad.text().get(start..at).is_some_and(|head| head.trim_start_matches(' ').chars().eq(['[', ']']))
    }

    /// Enter: on a boxed line (caret after the box) an empty box ends the list, else the next line
    /// opens a box with the same indent; anywhere else a plain newline.
    fn enter(&mut self) -> NotesOutcome {
        let caret = self.pad.caret();
        let line = line_around(self.pad.text(), caret);
        let boxed = self.pad.text().get(line.clone()).and_then(box_of);
        let Some(b) = boxed.filter(|b| self.pad.selection().is_none() && caret >= line.start + b.start + 4) else {
            return self.insert("\n");
        };
        let at = line.start + b.start;
        if line.end == at + 4 && caret == line.end {
            return self.splice_whole(at..line.end, "");
        }
        let next = format!("\n{}{}", " ".repeat(b.start), new_box());
        self.splice_whole(caret..caret, &next)
    }

    fn insert(&mut self, s: &str) -> NotesOutcome {
        let before = self.pad.text().len();
        let had = self.pad.selection().is_some();
        let fit = self.pad.insert(s);
        self.edited(before, had, Some(fit))
    }

    pub(super) fn key(&mut self, k: NoteKey) -> NotesOutcome {
        let had_message = self.message.take().is_some();
        let confirming = std::mem::take(&mut self.confirm_close);
        let out = self.apply(k, confirming);
        match (out, had_message) {
            (NotesOutcome::Nothing, true) => NotesOutcome::Redraw,
            (out, _) => out,
        }
    }

    fn apply(&mut self, k: NoteKey, confirming: bool) -> NotesOutcome {
        let vertical = matches!(k, NoteKey::Move { to: Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown, .. });
        if !vertical {
            self.goal = None;
        }
        match k {
            NoteKey::Escape if confirming => NotesOutcome::Redraw,
            NoteKey::Escape => NotesOutcome::Close,
            NoteKey::NewTab => NotesOutcome::Tabs(TabMove::New),
            NoteKey::ReopenTab => NotesOutcome::Tabs(TabMove::Reopen),
            NoteKey::NextTab => NotesOutcome::Tabs(TabMove::Next),
            NoteKey::PrevTab => NotesOutcome::Tabs(TabMove::Prev),
            NoteKey::Jump(n) => NotesOutcome::Tabs(TabMove::Jump(n)),
            NoteKey::CloseTab => self.close_tab(confirming),
            NoteKey::Move { to, extend } => {
                self.motion(to, extend);
                self.follow_caret();
                NotesOutcome::Redraw
            }
            NoteKey::SelectAll => {
                self.pad.select_all();
                self.follow_caret();
                NotesOutcome::Redraw
            }
            NoteKey::Copy | NoteKey::Cut => self.copy(k == NoteKey::Cut),
            NoteKey::Paste if self.read_only.is_some() => self.refuse(),
            NoteKey::Paste => NotesOutcome::Paste,
            _ if self.read_only.is_some() => self.refuse(),
            NoteKey::Tick => {
                let out = self.toggle_line(self.pad.caret());
                self.follow_caret();
                out
            }
            NoteKey::Char(' ') if self.brackets_before_caret() => {
                self.splice_whole(self.pad.caret().saturating_sub(2)..self.pad.caret(), &new_box())
            }
            NoteKey::Char(c) => self.insert(c.encode_utf8(&mut [0; 4])),
            NoteKey::Enter => self.enter(),
            NoteKey::Tab => self.insert(TAB),
            NoteKey::Backspace => self.delete_with(Pad::backspace),
            NoteKey::Delete => self.delete_with(Pad::delete),
            NoteKey::WordBackspace => self.delete_with(Pad::delete_word_back),
            NoteKey::WordDelete => self.delete_with(Pad::delete_word_forward),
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

    fn delete_with(&mut self, f: fn(&mut Pad) -> bool) -> NotesOutcome {
        if f(&mut self.pad) {
            self.dirty = true;
            self.follow_caret();
            NotesOutcome::Redraw
        } else {
            NotesOutcome::Nothing
        }
    }

    fn copy(&mut self, cut: bool) -> NotesOutcome {
        let Some(text) = self.pad.selected() else { return NotesOutcome::Nothing };
        if text.len() > MAX_INPUT {
            self.message = Some("selection too large to copy (4 KiB at most)".to_string());
            return NotesOutcome::Redraw;
        }
        NotesOutcome::Copy { text: text.to_string(), cut: cut && self.read_only.is_none() }
    }

    fn motion(&mut self, to: Motion, extend: bool) {
        let p = &self.pad;
        let at = match to {
            Motion::Left => p.left_of(p.caret()),
            Motion::Right => p.right_of(p.caret()),
            Motion::WordLeft => p.word_left_of(p.caret()),
            Motion::WordRight => p.word_right_of(p.caret()),
            Motion::Home => p.line_start_of(p.caret()),
            Motion::End => p.line_end_of(p.caret()),
            Motion::DocStart => 0,
            Motion::DocEnd => p.text().len(),
            Motion::Up => return self.vertical(false, 1, extend),
            Motion::Down => return self.vertical(true, 1, extend),
            Motion::PageUp => return self.vertical(false, self.rows.saturating_sub(1).max(1), extend),
            Motion::PageDown => return self.vertical(true, self.rows.saturating_sub(1).max(1), extend),
        };
        self.pad.set_caret(at, extend);
    }

    /// Moves `step` rows keeping the goal column; the first and last rows do not move.
    fn vertical(&mut self, down: bool, step: usize, extend: bool) {
        let ls = lines(self.pad.text(), self.width);
        let (row, col) = locate(self.pad.text(), &ls, self.pad.caret());
        let goal = *self.goal.get_or_insert(col);
        let last = ls.len().saturating_sub(1);
        let target = if down { (row + step).min(last) } else { row.saturating_sub(step) };
        if target != row {
            let at = offset_at(self.pad.text(), &ls, target, goal);
            self.pad.set_caret(at, extend);
        }
    }

    /// The clipboard's text, as typed: cleaned, cut to the cap.
    pub(super) fn paste(&mut self, text: &str) -> NotesOutcome {
        self.message = None;
        if self.read_only.is_some() {
            return self.refuse();
        }
        self.goal = None;
        self.insert(text)
    }

    /// The copy command's result: a cut removes the selection once it started.
    pub(super) fn after_copy(&mut self, cut: bool, result: Result<(), String>) -> NotesOutcome {
        match result {
            Ok(()) => {
                if cut && self.read_only.is_none() && self.pad.take_selection().is_some() {
                    self.dirty = true;
                    self.follow_caret();
                    return NotesOutcome::Redraw;
                }
                NotesOutcome::Nothing
            }
            Err(m) => {
                self.message = Some(m);
                NotesOutcome::Redraw
            }
        }
    }

    /// The start of the line whose box cells hold `column` on wrapped row `row` (only a line's first row has them).
    fn box_hit(&self, ls: &[crate::features::notes::lines::Line], row: usize, column: u16) -> Option<usize> {
        let start = ls.get(row)?.start;
        let range = line_around(self.pad.text(), start);
        if range.start != start {
            return None;
        }
        let b = box_of(self.pad.text().get(range)?)?;
        let first = u16::try_from(b.start).ok()?;
        (first..first.saturating_add(3)).contains(&column).then_some(start)
    }

    /// A left press on visible text row `row`, cell `column`.
    pub(super) fn click(&mut self, row: usize, column: u16) -> NotesOutcome {
        self.cancel_confirm();
        let ls = lines(self.pad.text(), self.width);
        let at = offset_at(self.pad.text(), &ls, self.top + row, column);
        if let Some(start) = self.box_hit(&ls, self.top + row, column) {
            return if self.read_only.is_some() { self.refuse() } else { self.toggle_line(start) };
        }
        self.pad.set_caret(at, false);
        self.goal = None;
        NotesOutcome::Redraw
    }

    /// The wheel: scrolls `rows` (positive: down) without moving the caret.
    pub(super) fn scroll(&mut self, rows: i32) -> NotesOutcome {
        let total = lines(self.pad.text(), self.width).len();
        let max = total.saturating_sub(self.rows);
        let top = if rows >= 0 { self.top.saturating_add(rows as usize) } else { self.top.saturating_sub(rows.unsigned_abs() as usize) };
        let top = top.min(max);
        if top == self.top {
            return NotesOutcome::Nothing;
        }
        self.top = top;
        NotesOutcome::Redraw
    }
}

#[cfg(test)]
mod tests;
