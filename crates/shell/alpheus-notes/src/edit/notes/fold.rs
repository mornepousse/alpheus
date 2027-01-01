//! View-only collapsible sections under `# `, `## ` and `### ` headings (`Ctrl+.`).
//!
//! Folding hides lines under a heading in the visual row list without modifying the plain-text
//! file on disk. Any edit clears folds, and moving or jumping (`Ctrl+F`) into a folded section
//! automatically unfolds it so text is never silently hidden.
//!
//! Never: do I/O, panic, slice unchecked or log.
//! See: docs/features/notes.md

use super::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::text::lines::{Line, lines};
use std::collections::BTreeSet;
use std::ops::Range;

/// Heading level of a logical line: `# ` → 1, `## ` → 2, `### ` → 3.
pub fn heading_level(line: &str) -> Option<u8> {
    let rest = line.trim_start_matches(' ');
    if rest.starts_with("# ") {
        Some(1)
    } else if rest.starts_with("## ") {
        Some(2)
    } else if rest.starts_with("### ") {
        Some(3)
    } else {
        None
    }
}

/// 0-based logical line index holding byte offset `at` in `text`.
pub fn logical_line_index(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.as_bytes().get(..end).map_or(0, |head| head.iter().filter(|&&b| b == b'\n').count())
}

/// Byte start and end of logical line `target_idx`.
fn logical_line_range(text: &str, target_idx: usize) -> Option<Range<usize>> {
    let mut offset = 0usize;
    for (idx, line) in text.split('\n').enumerate() {
        let end = offset.saturating_add(line.len());
        if idx == target_idx {
            return Some(offset..end);
        }
        offset = end.saturating_add(1);
    }
    None
}

/// Logical line index range `(heading_idx + 1)..end` belonging to the heading at `heading_idx`.
/// Returns `None` if `heading_idx` is not a heading or has no body lines beneath it.
pub fn section_range(text: &str, heading_idx: usize) -> Option<Range<usize>> {
    let all: Vec<&str> = text.split('\n').collect();
    let level = heading_level(all.get(heading_idx).copied()?)?;
    let mut end = heading_idx + 1;
    while let Some(&line) = all.get(end) {
        if heading_level(line).is_some_and(|l| l <= level) {
            break;
        }
        end += 1;
    }
    (end > heading_idx + 1).then_some((heading_idx + 1)..end)
}

/// Heading index to toggle when the caret sits on `line_idx`: `line_idx` itself if it is a
/// collapsible heading, else the nearest enclosing collapsible heading above it.
pub fn target_heading(text: &str, line_idx: usize) -> Option<usize> {
    if section_range(text, line_idx).is_some() {
        return Some(line_idx);
    }
    for i in (0..line_idx).rev() {
        if let Some(range) = section_range(text, i)
            && range.contains(&line_idx)
        {
            return Some(i);
        }
    }
    None
}

/// Visual rows of `text` at `width` with every logical line hidden by `folded` omitted.
pub fn visible_lines(text: &str, width: u16, folded: &BTreeSet<usize>) -> Vec<Line> {
    let all = lines(text, width);
    if folded.is_empty() {
        return all;
    }
    let hidden = hidden_set(text, folded);
    if hidden.is_empty() {
        return all;
    }
    let kept: Vec<Line> = all.into_iter().filter(|l| !hidden.contains(&logical_line_index(text, l.start))).collect();
    if kept.is_empty() { lines(text, width) } else { kept }
}

fn hidden_set(text: &str, folded: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut hidden = BTreeSet::new();
    for &h in folded {
        if let Some(range) = section_range(text, h) {
            for idx in range {
                hidden.insert(idx);
            }
        }
    }
    hidden
}

impl Notes {
    /// Visual rows taking collapsed heading sections into account.
    pub fn visible_lines(&self, width: u16) -> Vec<Line> {
        visible_lines(self.pad.text(), width, &self.folded)
    }

    /// Number of hidden logical lines if `line_start` is the start of a folded heading.
    pub fn fold_badge_for(&self, line_start: usize) -> Option<usize> {
        if self.folded.is_empty() {
            return None;
        }
        let idx = logical_line_index(self.pad.text(), line_start);
        let range = logical_line_range(self.pad.text(), idx)?;
        if range.start != line_start || !self.folded.contains(&idx) {
            return None;
        }
        section_range(self.pad.text(), idx).map(|r| r.len())
    }

    /// Clears all collapsed sections (called before edits so line indices never drift).
    pub(super) fn unfold_all(&mut self) {
        self.folded.clear();
    }

    /// Unfolds any section hiding `offset` so the caret or a search match is always visible.
    pub(super) fn unfold_containing(&mut self, offset: usize) {
        if self.folded.is_empty() {
            return;
        }
        let idx = logical_line_index(self.pad.text(), offset);
        let text = self.pad.text();
        let to_open: Vec<usize> =
            self.folded.iter().copied().filter(|&h| section_range(text, h).is_some_and(|r| r.contains(&idx))).collect();
        for h in to_open {
            self.folded.remove(&h);
        }
    }

    /// Whether the caret is currently on or inside a foldable heading section.
    pub(super) fn can_fold_at_caret(&self) -> bool {
        let text = self.pad.text();
        let cur = logical_line_index(text, self.pad.caret());
        target_heading(text, cur).is_some()
    }

    /// `Ctrl+.`: collapses or expands the heading section holding the caret. Works read-only too.
    pub(super) fn toggle_fold(&mut self) -> NotesOutcome {
        let text = self.pad.text();
        let cur = logical_line_index(text, self.pad.caret());
        let Some(heading) = target_heading(text, cur) else {
            return NotesOutcome::Nothing;
        };
        if !self.folded.remove(&heading) {
            self.folded.insert(heading);
            if cur != heading
                && let Some(r) = logical_line_range(text, heading)
            {
                self.pad.set_caret(r.end, false);
            }
        }
        self.goal = None;
        self.follow_caret();
        NotesOutcome::Redraw
    }
}
