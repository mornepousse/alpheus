//! A pad's copy, cut and paste, as outcomes for the glue.
//!
//! Never: do I/O, panic or log; the text goes to the glue, never to a log.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::edit::undo::EditKind;
use alpheus_common::exec::executor::MAX_INPUT;

impl Notes {
    pub(super) fn copy(&mut self, cut: bool) -> NotesOutcome {
        let Some(text) = self.pad.selected() else { return NotesOutcome::Nothing };
        if text.len() > MAX_INPUT {
            self.message = Some("selection too large to copy (4 KiB at most)".to_string());
            return NotesOutcome::Redraw;
        }
        NotesOutcome::Copy { text: text.to_string(), cut: cut && self.read_only.is_none() }
    }

    /// The clipboard's text, as typed: cleaned, cut to the cap.
    pub fn paste(&mut self, text: &str) -> NotesOutcome {
        self.message = None;
        if self.read_only.is_some() {
            return self.refuse();
        }
        self.goal = None;
        self.insert(text)
    }

    /// The copy command's result: a cut removes the selection once it started.
    pub fn after_copy(&mut self, cut: bool, result: Result<(), String>) -> NotesOutcome {
        match result {
            Ok(()) => {
                if cut && self.read_only.is_none() {
                    let before = self.snap();
                    if self.pad.take_selection().is_some() {
                        self.undo.record(before, EditKind::Boundary);
                        self.dirty = true;
                        self.follow_caret();
                        return NotesOutcome::Redraw;
                    }
                }
                NotesOutcome::Nothing
            }
            Err(m) => {
                self.message = Some(m);
                NotesOutcome::Redraw
            }
        }
    }
}
