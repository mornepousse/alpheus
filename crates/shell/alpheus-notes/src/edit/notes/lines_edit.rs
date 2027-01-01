//! Line-level editing: smart Tab/Shift+Tab indentation, Alt+Up/Down line moving, Ctrl+Shift+K line
//! deletion. Pure over `Pad`: never panics, never slices unchecked, never logs.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::edit::undo::EditKind;
use crate::text::box_at::box_of;
use crate::text::clean::TAB;
use crate::text::marks::line_around;
use crate::text::pad::CAP;
use std::ops::Range;

/// Byte range covering all complete logical lines touched by the selection (or the caret's line).
/// A selection ending right at column 0 of a later line does not pull that trailing line in.
fn selected_lines_range(text: &str, caret: usize, selection: Option<Range<usize>>) -> Range<usize> {
    match selection {
        Some(sel) => {
            let start = line_around(text, sel.start).start;
            let end_probe = if sel.end > sel.start && text.as_bytes().get(sel.end.saturating_sub(1)) == Some(&b'\n') {
                sel.end.saturating_sub(1)
            } else {
                sel.end
            };
            let end = line_around(text, end_probe).end;
            start..end
        }
        None => line_around(text, caret),
    }
}

/// Prefix byte length (spaces + marker) of a list line (`[ ] `, `[x] `, `- `, `* `, `N. `).
fn list_prefix_end(line: &str) -> Option<usize> {
    if let Some(b) = box_of(line) {
        return Some(b.start + 4);
    }
    let indent = line.len().saturating_sub(line.trim_start_matches(' ').len());
    let rest = line.get(indent..)?;
    if rest.starts_with("- ") || rest.starts_with("* ") {
        return Some(indent + 2);
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && rest.get(digits..).is_some_and(|after| after.starts_with(". ")) {
        return Some(indent + digits + 2);
    }
    None
}

impl Notes {
    /// Smart `Tab`: indents every selected line when a selection is active, indents the whole line
    /// when the caret sits in a list prefix, else inserts four spaces at the caret.
    pub(super) fn indent_or_tab(&mut self) -> NotesOutcome {
        if self.pad.selection().is_some() {
            return self.indent_selected_lines();
        }
        let caret = self.pad.caret();
        let line_range = line_around(self.pad.text(), caret);
        let line = self.pad.text().get(line_range.clone()).unwrap_or("");
        if let Some(prefix_end) = list_prefix_end(line)
            && caret <= line_range.start + prefix_end
        {
            let before = self.snap();
            if self.pad.insert_keeping(line_range.start, TAB) {
                self.unfold_all();
                self.undo.record(before, EditKind::Boundary);
                self.dirty = true;
            } else {
                self.show_full();
            }
            self.follow_caret();
            return NotesOutcome::Redraw;
        }
        self.insert_with_kind(TAB, EditKind::Boundary)
    }

    fn indent_selected_lines(&mut self) -> NotesOutcome {
        let before = self.snap();
        let text = self.pad.text();
        let caret = self.pad.caret();
        let anchor = self.pad.selection().map(|s| if s.start == caret { s.end } else { s.start });
        let block = selected_lines_range(text, caret, self.pad.selection());
        let slice = text.get(block.clone()).unwrap_or("");
        let line_count = slice.split('\n').count();
        let added = line_count.saturating_mul(TAB.len());
        if text.len().saturating_add(added) > CAP {
            self.show_full();
            return NotesOutcome::Redraw;
        }
        let mut out = String::with_capacity(text.len() + added);
        out.push_str(text.get(..block.start).unwrap_or(""));
        let mut line_starts = Vec::with_capacity(line_count);
        let mut offset = block.start;
        for (idx, line) in slice.split('\n').enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            line_starts.push(offset);
            out.push_str(TAB);
            out.push_str(line);
            offset = offset.saturating_add(line.len()).saturating_add(1);
        }
        out.push_str(text.get(block.end..).unwrap_or(""));
        let shift = |pos: usize| -> usize {
            let count = line_starts.iter().filter(|&&ls| ls <= pos).count();
            pos.saturating_add(count.saturating_mul(TAB.len()))
        };
        let new_caret = shift(caret);
        let new_anchor = anchor.map(shift);
        self.unfold_all();
        self.pad.restore(out, new_caret, new_anchor);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// `Shift+Tab`: removes up to four leading spaces from each selected line (or the caret's line).
    pub(super) fn unindent(&mut self) -> NotesOutcome {
        let before = self.snap();
        let text = self.pad.text();
        let caret = self.pad.caret();
        let anchor = self.pad.selection().map(|s| if s.start == caret { s.end } else { s.start });
        let block = selected_lines_range(text, caret, self.pad.selection());
        let slice = text.get(block.clone()).unwrap_or("");

        let mut out = String::with_capacity(text.len());
        out.push_str(text.get(..block.start).unwrap_or(""));
        let mut removed_runs: Vec<(usize, usize)> = Vec::new();
        let mut total_removed = 0usize;
        let mut offset = block.start;
        for (idx, line) in slice.split('\n').enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            let drop_n = line.bytes().take(TAB.len()).take_while(|&b| b == b' ').count();
            if drop_n > 0 {
                removed_runs.push((offset, drop_n));
                total_removed += drop_n;
            }
            out.push_str(line.get(drop_n..).unwrap_or(""));
            offset = offset.saturating_add(line.len()).saturating_add(1);
        }
        if total_removed == 0 {
            return NotesOutcome::Nothing;
        }
        out.push_str(text.get(block.end..).unwrap_or(""));
        let shift = |pos: usize| -> usize {
            let mut delta = 0usize;
            for &(ls, n) in &removed_runs {
                if pos >= ls + n {
                    delta += n;
                } else if pos > ls {
                    delta += pos - ls;
                }
            }
            pos.saturating_sub(delta)
        };
        let new_caret = shift(caret);
        let new_anchor = anchor.map(shift);
        self.unfold_all();
        self.pad.restore(out, new_caret, new_anchor);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// `Alt+Up` / `Alt+Down`: swaps the selected logical line block (or caret's line) with the
    /// neighbouring line above or below, keeping caret and selection inside the moved block.
    pub(super) fn move_lines(&mut self, up: bool) -> NotesOutcome {
        let text = self.pad.text();
        let caret = self.pad.caret();
        let anchor = self.pad.selection().map(|s| if s.start == caret { s.end } else { s.start });
        let block = selected_lines_range(text, caret, self.pad.selection());
        let (out, new_caret, new_anchor) = if up {
            if block.start == 0 {
                return NotesOutcome::Nothing;
            }
            let prev = line_around(text, block.start.saturating_sub(1));
            let prev_text = text.get(prev.clone()).unwrap_or("");
            let block_text = text.get(block.clone()).unwrap_or("");
            let mut out = String::with_capacity(text.len());
            out.push_str(text.get(..prev.start).unwrap_or(""));
            out.push_str(block_text);
            out.push('\n');
            out.push_str(prev_text);
            out.push_str(text.get(block.end..).unwrap_or(""));
            let shift = block.start.saturating_sub(prev.start);
            (out, caret.saturating_sub(shift), anchor.map(|a| a.saturating_sub(shift)))
        } else {
            if block.end >= text.len() {
                return NotesOutcome::Nothing;
            }
            let next = line_around(text, block.end.saturating_add(1));
            let block_text = text.get(block.clone()).unwrap_or("");
            let next_text = text.get(next.clone()).unwrap_or("");
            let mut out = String::with_capacity(text.len());
            out.push_str(text.get(..block.start).unwrap_or(""));
            out.push_str(next_text);
            out.push('\n');
            out.push_str(block_text);
            out.push_str(text.get(next.end..).unwrap_or(""));
            let shift = next.end.saturating_sub(block.end);
            (out, caret.saturating_add(shift), anchor.map(|a| a.saturating_add(shift)))
        };
        let before = self.snap();
        self.unfold_all();
        self.pad.restore(out, new_caret, new_anchor);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// `Ctrl+Shift+K`: deletes the logical line holding the caret (and its separating newline).
    pub(super) fn delete_line(&mut self) -> NotesOutcome {
        let text = self.pad.text();
        if text.is_empty() {
            return NotesOutcome::Nothing;
        }
        let line = line_around(text, self.pad.caret());
        let range = if line.end < text.len() {
            line.start..line.end.saturating_add(1)
        } else if line.start > 0 {
            line.start.saturating_sub(1)..line.end
        } else {
            line
        };
        self.splice_whole(range, "")
    }
}
