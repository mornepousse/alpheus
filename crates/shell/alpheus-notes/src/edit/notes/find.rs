//! In-pad case-insensitive search (`Ctrl+F`, `F3`/`Ctrl+G`).
//!
//! Pure over the pad's UTF-8 buffer: never slices unchecked, handles Unicode case-folding length
//! changes safely, never panics and never logs query or note text.
//!
//! See: docs/features/notes.md.

use super::Notes;
use crate::edit::keys::NoteKey;
use crate::edit::motion::Motion;
use crate::edit::notes_outcome::NotesOutcome;
use crate::tabs::tab_move::TabMove;
use std::ops::Range;

/// Maximum characters held in the search bar query.
const MAX_QUERY_CHARS: usize = 64;

/// Active search state while the search bar is open (`Ctrl+F` to `Esc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    pub query: String,
    pub matches: Vec<Range<usize>>,
    pub current: Option<usize>,
    /// Byte offset where the search started, used to pick the nearest match when the query edits.
    origin: usize,
}

/// Non-overlapping case-insensitive matches of `query` in `text`, as valid UTF-8 byte ranges in
/// `text`. Empty `query` returns an empty list.
pub fn find_all(text: &str, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut lowered = String::with_capacity(text.len());
    // Maps each byte in `lowered` back to the enclosing scalar's `(start, end)` range in `text`.
    let mut map: Vec<(usize, usize)> = Vec::with_capacity(text.len());
    for (byte_idx, ch) in text.char_indices() {
        let end = byte_idx + ch.len_utf8();
        for lc in ch.to_lowercase() {
            let before = lowered.len();
            lowered.push(lc);
            for _ in before..lowered.len() {
                map.push((byte_idx, end));
            }
        }
    }

    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(slice) = lowered.get(at..) {
        let Some(rel) = slice.find(&needle) else { break };
        let start_l = at + rel;
        let end_l = start_l + needle.len();
        if let (Some(&(orig_start, _)), Some(&(_, orig_end))) = (map.get(start_l), map.get(end_l.saturating_sub(1)))
            && orig_start < orig_end
            && text.is_char_boundary(orig_start)
            && text.is_char_boundary(orig_end)
        {
            out.push(orig_start..orig_end);
        }
        at = end_l;
    }
    out
}

impl Notes {
    /// Active search state, if the search bar is open.
    pub fn find(&self) -> Option<&Find> {
        self.find.as_ref()
    }

    /// Closes the search bar; returns true if it was open.
    pub fn close_find(&mut self) -> bool {
        self.find.take().is_some()
    }

    /// Opens the search bar (`Ctrl+F`), pre-filling from a single-line selection if one exists.
    pub(super) fn open_find(&mut self) -> NotesOutcome {
        let origin = self.pad.selection().map_or_else(|| self.pad.caret(), |r| r.start);
        let prefill = self
            .pad
            .selected()
            .filter(|s| !s.is_empty() && !s.contains('\n') && s.chars().count() <= MAX_QUERY_CHARS)
            .map_or_else(String::new, str::to_string);
        let matches = find_all(self.pad.text(), &prefill);
        let current = first_from(&matches, origin);
        if let Some(i) = current
            && let Some(r) = matches.get(i)
        {
            self.pad.select_range(r.start, r.end);
            self.follow_caret();
        }
        self.find = Some(Find { query: prefill, matches, current, origin });
        NotesOutcome::Redraw
    }

    /// Handles a key while the search bar is open.
    pub(super) fn key_in_find(&mut self, k: NoteKey, confirming: bool) -> NotesOutcome {
        match k {
            NoteKey::Escape => {
                self.find = None;
                NotesOutcome::Redraw
            }
            NoteKey::Find | NoteKey::FindNext | NoteKey::Enter | NoteKey::Move { to: Motion::Down, .. } => self.step_match(true),
            NoteKey::FindPrev | NoteKey::Move { to: Motion::Up, .. } => self.step_match(false),
            NoteKey::Char(c) => self.push_find_char(c),
            NoteKey::Backspace => self.pop_find_char(),
            NoteKey::WordBackspace => self.pop_find_word(),
            NoteKey::Copy => self.copy(false),
            NoteKey::NewTab => {
                self.find = None;
                NotesOutcome::Tabs(TabMove::New)
            }
            NoteKey::ReopenTab => {
                self.find = None;
                NotesOutcome::Tabs(TabMove::Reopen)
            }
            NoteKey::NextTab => {
                self.find = None;
                NotesOutcome::Tabs(TabMove::Next)
            }
            NoteKey::PrevTab => {
                self.find = None;
                NotesOutcome::Tabs(TabMove::Prev)
            }
            NoteKey::Jump(n) => {
                self.find = None;
                NotesOutcome::Tabs(TabMove::Jump(n))
            }
            NoteKey::CloseTab => {
                self.find = None;
                self.close_tab(confirming)
            }
            _ => NotesOutcome::Nothing,
        }
    }

    /// `F3` / `Ctrl+G` outside the search bar: steps to the next (or previous) occurrence of the
    /// current single-line selection, if any.
    pub(super) fn step_selection(&mut self, forward: bool) -> NotesOutcome {
        let Some(sel_range) = self.pad.selection() else { return NotesOutcome::Nothing };
        let Some(selected) = self.pad.text().get(sel_range.clone()) else { return NotesOutcome::Nothing };
        if selected.is_empty() || selected.contains('\n') || selected.chars().count() > MAX_QUERY_CHARS {
            return NotesOutcome::Nothing;
        }
        let matches = find_all(self.pad.text(), selected);
        if matches.is_empty() {
            return NotesOutcome::Nothing;
        }
        let target = if forward {
            matches.iter().position(|r| r.start > sel_range.start).unwrap_or(0)
        } else {
            matches.iter().rposition(|r| r.start < sel_range.start).unwrap_or(matches.len() - 1)
        };
        if let Some(r) = matches.get(target) {
            self.pad.select_range(r.start, r.end);
            self.follow_caret();
            NotesOutcome::Redraw
        } else {
            NotesOutcome::Nothing
        }
    }

    fn push_find_char(&mut self, c: char) -> NotesOutcome {
        let Some(f) = self.find.as_mut() else { return NotesOutcome::Nothing };
        if f.query.chars().count() >= MAX_QUERY_CHARS {
            return NotesOutcome::Nothing;
        }
        f.query.push(c);
        self.recompute_find();
        NotesOutcome::Redraw
    }

    fn pop_find_char(&mut self) -> NotesOutcome {
        let Some(f) = self.find.as_mut() else { return NotesOutcome::Nothing };
        if f.query.pop().is_none() {
            return NotesOutcome::Nothing;
        }
        self.recompute_find();
        NotesOutcome::Redraw
    }

    fn pop_find_word(&mut self) -> NotesOutcome {
        let Some(f) = self.find.as_mut() else { return NotesOutcome::Nothing };
        let before = f.query.len();
        while f.query.ends_with(|c: char| !c.is_alphanumeric() && c != '_') {
            f.query.pop();
        }
        while f.query.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            f.query.pop();
        }
        if f.query.len() == before {
            return NotesOutcome::Nothing;
        }
        self.recompute_find();
        NotesOutcome::Redraw
    }

    fn recompute_find(&mut self) {
        let Some(f) = self.find.as_mut() else { return };
        let matches = find_all(self.pad.text(), &f.query);
        let current = first_from(&matches, f.origin);
        let picked = current.and_then(|i| matches.get(i)).cloned();
        f.matches = matches;
        f.current = current;
        if let Some(r) = picked {
            self.pad.select_range(r.start, r.end);
            self.follow_caret();
        } else {
            self.pad.set_caret(f.origin, false);
            self.follow_caret();
        }
    }

    fn step_match(&mut self, forward: bool) -> NotesOutcome {
        let Some(f) = self.find.as_mut() else { return NotesOutcome::Nothing };
        let len = f.matches.len();
        if len == 0 {
            return NotesOutcome::Nothing;
        }
        let next = match f.current {
            Some(i) if forward => (i + 1) % len,
            Some(i) => (i + len - 1) % len,
            None if forward => 0,
            None => len - 1,
        };
        f.current = Some(next);
        if let Some(r) = f.matches.get(next).cloned() {
            self.pad.select_range(r.start, r.end);
            self.follow_caret();
        }
        NotesOutcome::Redraw
    }
}

/// First match whose start is at or after `origin`, wrapping to 0 when none follows.
fn first_from(matches: &[Range<usize>], origin: usize) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    Some(matches.iter().position(|r| r.start >= origin).unwrap_or(0))
}
