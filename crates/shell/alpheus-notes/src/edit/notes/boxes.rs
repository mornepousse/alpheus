//! A pad's checkboxes: the tick, the box Enter opens, the click on a box.
//!
//! Never: do I/O, panic or log.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::edit::undo::EditKind;
use crate::text::box_at::{box_of, new_box};
use crate::text::lines::offset_at;
use crate::text::lists::list_of;
use crate::text::marks::line_around;

impl Notes {
    /// Flips the box of the line holding `at` (`X` unticks), or opens one after the indent; the
    /// caret and the selection keep their place in the text.
    pub(super) fn toggle_line(&mut self, at: usize) -> NotesOutcome {
        let before = self.snap();
        let range = line_around(self.pad.text(), at);
        let line = self.pad.text().get(range.clone()).unwrap_or("");
        let done = if let Some(b) = box_of(line) {
            self.pad.retype(range.start + b.start + 1, if b.ticked { ' ' } else { 'x' })
        } else {
            let indent = line.len() - line.trim_start_matches(' ').len();
            self.pad.insert_keeping(range.start + indent, &new_box())
        };
        if done {
            self.unfold_all();
            self.undo.record(before, EditKind::Boundary);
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

    /// Enter: on a boxed or list line (caret after the marker) an empty marker ends the list, else
    /// the next line opens a new box/bullet/incremented number with the same indent; anywhere else
    /// a plain newline.
    pub(super) fn enter(&mut self) -> NotesOutcome {
        let caret = self.pad.caret();
        let line = line_around(self.pad.text(), caret);
        let text_line = self.pad.text().get(line.clone()).unwrap_or("");
        if self.pad.selection().is_none() {
            if let Some(b) = box_of(text_line).filter(|b| caret >= line.start + b.start + 4) {
                let at = line.start + b.start;
                if line.end == at + 4 && caret == line.end {
                    return self.splice_whole(at..line.end, "");
                }
                let next = format!("\n{}{}", " ".repeat(b.start), new_box());
                return self.splice_whole(caret..caret, &next);
            }
            if let Some(list) = list_of(text_line).filter(|l| caret >= line.start + l.end) {
                let at = line.start + list.indent;
                if line.end == line.start + list.end && caret == line.end {
                    return self.splice_whole(at..line.end, "");
                }
                let next = format!("\n{}", list.next_marker());
                return self.splice_whole(caret..caret, &next);
            }
        }
        self.insert("\n")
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
        self.click_at(row, column, false).0
    }

    /// Left press with optional Shift selection extension; returns `(outcome, starts_drag)` where
    /// `starts_drag` is false when the click toggled a checkbox.
    pub fn click_at(&mut self, row: usize, column: u16, extend: bool) -> (NotesOutcome, bool) {
        self.cancel_confirm();
        self.close_find();
        self.undo.break_group();
        let ls = self.visible_lines(self.width);
        let at = offset_at(self.pad.text(), &ls, self.top + row, column);
        if !extend && let Some(start) = self.box_hit(&ls, self.top + row, column) {
            let out = if self.read_only.is_some() { self.refuse() } else { self.toggle_line(start) };
            return (out, false);
        }
        self.pad.set_caret(at, extend);
        self.goal = None;
        (NotesOutcome::Redraw, true)
    }

    /// Extends the selection while dragging the mouse to visible text `(row, column)`.
    pub fn drag_to(&mut self, row: usize, column: u16) -> NotesOutcome {
        let ls = self.visible_lines(self.width);
        let at = offset_at(self.pad.text(), &ls, self.top + row, column);
        if at == self.pad.caret() {
            return NotesOutcome::Nothing;
        }
        self.pad.set_caret(at, true);
        self.goal = None;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// Double-click: selects the word (or space/punctuation run) under visible `(row, column)`.
    pub fn select_word_at(&mut self, row: usize, column: u16) -> NotesOutcome {
        self.cancel_confirm();
        self.close_find();
        self.undo.break_group();
        let ls = self.visible_lines(self.width);
        let at = offset_at(self.pad.text(), &ls, self.top + row, column);
        let r = self.pad.word_range_at(at);
        self.pad.select_range(r.start, r.end);
        self.goal = None;
        NotesOutcome::Redraw
    }

    /// Triple-click: selects the entire logical line holding visible `row`.
    pub fn select_line_at(&mut self, row: usize) -> NotesOutcome {
        self.cancel_confirm();
        self.close_find();
        self.undo.break_group();
        let ls = self.visible_lines(self.width);
        let at = offset_at(self.pad.text(), &ls, self.top + row, 0);
        let r = line_around(self.pad.text(), at);
        self.pad.select_range(r.start, r.end);
        self.goal = None;
        NotesOutcome::Redraw
    }
}
