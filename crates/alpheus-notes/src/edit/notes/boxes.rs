//! A pad's checkboxes: the tick, the box Enter opens, the click on a box.
//!
//! Never: do I/O, panic or log.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::text::box_at::{box_of, new_box};
use crate::text::lines::{lines, offset_at};
use crate::text::marks::line_around;

impl Notes {
    /// Flips the box of the line holding `at` (`X` unticks), or opens one after the indent; the
    /// caret and the selection keep their place in the text.
    pub(super) fn toggle_line(&mut self, at: usize) -> NotesOutcome {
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

    /// No selection, and only spaces then `[]` stand between the line's start and the caret.
    pub(super) fn brackets_before_caret(&self) -> bool {
        let at = self.pad.caret();
        let start = line_around(self.pad.text(), at).start;
        self.pad.selection().is_none()
            && self.pad.text().get(start..at).is_some_and(|head| head.trim_start_matches(' ').chars().eq(['[', ']']))
    }

    /// Enter: on a boxed line (caret after the box) an empty box ends the list, else the next line
    /// opens a box with the same indent; anywhere else a plain newline.
    pub(super) fn enter(&mut self) -> NotesOutcome {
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

    /// The start of the line whose box cells hold `column` on wrapped row `row` (only a line's first row has them).
    fn box_hit(&self, ls: &[crate::text::lines::Line], row: usize, column: u16) -> Option<usize> {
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
    pub fn click(&mut self, row: usize, column: u16) -> NotesOutcome {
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
}
