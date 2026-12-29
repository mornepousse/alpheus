//! A pad's moves: the caret by a key, up and down by rows, the scroll.
//!
//! Never: do I/O, panic or log.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::motion::Motion;
use crate::edit::notes_outcome::NotesOutcome;
use crate::text::lines::{lines, locate, offset_at};

impl Notes {
    pub(super) fn motion(&mut self, to: Motion, extend: bool) {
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

    /// The wheel: scrolls `rows` (positive: down) without moving the caret.
    pub fn scroll(&mut self, rows: i32) -> NotesOutcome {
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
