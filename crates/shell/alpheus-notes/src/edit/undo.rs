//! Bounded in-memory undo/redo history for the active pad (`Ctrl+Z`, `Ctrl+Shift+Z` / `Ctrl+Y`).
//!
//! Lives only on `Notes` while the pad is open and is dropped on close or tab switch: zero
//! resident memory. Never panics, never slices unchecked, never logs.
//! See: docs/features/notes.md

use std::collections::VecDeque;

/// Maximum undo steps retained in memory for one pad.
pub const UNDO_MAX_STEPS: usize = 64;
/// Maximum combined UTF-8 bytes held across undo and redo snapshots (512 KiB).
pub const UNDO_MAX_BYTES: usize = 512 * 1024;

/// A saved pad state: full text, caret offset and optional selection anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub text: String,
    pub caret: usize,
    pub anchor: Option<usize>,
}

/// How an edit groups with the immediately preceding edit in the undo stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Consecutive typed characters coalesce into one undo step.
    Typing,
    /// Consecutive single-character deletions coalesce into one undo step.
    Deleting,
    /// Standalone action (Enter, Paste, Tick, line move, indent, cut, append) always opens a step.
    Boundary,
}

/// Bounded undo/redo stack with typing/deleting coalescing.
#[derive(Debug, Default)]
pub struct UndoStack {
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
    bytes: usize,
    last_kind: Option<EditKind>,
}

impl UndoStack {
    pub fn new() -> UndoStack {
        UndoStack::default()
    }

    /// Ends the current coalescing group (called on caret moves, clicks, search or undo/redo).
    pub fn break_group(&mut self) {
        self.last_kind = None;
    }

    /// Records the state `before` an edit of `kind`. Clears redo; coalesces consecutive `Typing`
    /// or `Deleting` runs so undoing reverts a whole typed word or deleted run at once.
    pub fn record(&mut self, before: Snapshot, kind: EditKind) {
        self.clear_redo();
        if kind != EditKind::Boundary && self.last_kind == Some(kind) && !self.undo.is_empty() {
            return;
        }
        self.bytes = self.bytes.saturating_add(before.text.len());
        self.undo.push_back(before);
        self.last_kind = Some(kind);
        self.trim();
    }

    /// Pops the previous snapshot, pushing `current` onto redo.
    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let prev = self.undo.pop_back()?;
        self.bytes = self.bytes.saturating_sub(prev.text.len());
        self.bytes = self.bytes.saturating_add(current.text.len());
        self.redo.push_back(current);
        self.last_kind = None;
        self.trim();
        Some(prev)
    }

    /// Pops the next snapshot from redo, pushing `current` back onto undo.
    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let next = self.redo.pop_back()?;
        self.bytes = self.bytes.saturating_sub(next.text.len());
        self.bytes = self.bytes.saturating_add(current.text.len());
        self.undo.push_back(current);
        self.last_kind = None;
        self.trim();
        Some(next)
    }

    fn clear_redo(&mut self) {
        while let Some(s) = self.redo.pop_back() {
            self.bytes = self.bytes.saturating_sub(s.text.len());
        }
    }

    /// Evicts oldest undo entries first (then oldest redo if still over cap) while past the step
    /// or byte budget, always keeping at least the newest undo step when non-empty.
    fn trim(&mut self) {
        while self.undo.len() > UNDO_MAX_STEPS || (self.bytes > UNDO_MAX_BYTES && self.undo.len() > 1) {
            let Some(dropped) = self.undo.pop_front() else { break };
            self.bytes = self.bytes.saturating_sub(dropped.text.len());
        }
        while self.redo.len() > UNDO_MAX_STEPS || (self.bytes > UNDO_MAX_BYTES && self.redo.len() > 1) {
            let Some(dropped) = self.redo.pop_front() else { break };
            self.bytes = self.bytes.saturating_sub(dropped.text.len());
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(text: &str, caret: usize) -> Snapshot {
        Snapshot { text: text.into(), caret, anchor: None }
    }

    #[test]
    fn coalesces_typing_breaks_on_boundary_and_redoes() {
        let mut s = UndoStack::new();
        s.record(snap("", 0), EditKind::Typing);
        s.record(snap("a", 1), EditKind::Typing);
        s.record(snap("ab", 2), EditKind::Typing);
        assert_eq!(s.len(), (1, 0), "typing run coalesced");

        s.record(snap("abc", 3), EditKind::Boundary);
        assert_eq!(s.len(), (2, 0), "boundary starts a new step");

        let back1 = s.undo(snap("abc\n", 4)).expect("undo 1");
        assert_eq!(back1, snap("abc", 3));
        let back2 = s.undo(back1).expect("undo 2");
        assert_eq!(back2, snap("", 0));
        assert_eq!(s.undo(back2.clone()), None);

        let fwd1 = s.redo(back2).expect("redo 1");
        assert_eq!(fwd1, snap("abc", 3));
        let fwd2 = s.redo(fwd1).expect("redo 2");
        assert_eq!(fwd2, snap("abc\n", 4));
        assert_eq!(s.redo(fwd2), None);
    }

    #[test]
    fn new_edit_clears_redo_and_enforces_step_and_byte_caps() {
        let mut s = UndoStack::new();
        for i in 0..(UNDO_MAX_STEPS + 10) {
            s.record(snap(&format!("step {i}"), 0), EditKind::Boundary);
        }
        assert_eq!(s.len().0, UNDO_MAX_STEPS);

        let prev = s.undo(snap("now", 0)).expect("undo");
        assert_eq!(s.len().1, 1);
        s.record(prev, EditKind::Boundary);
        assert_eq!(s.len().1, 0, "new edit clears redo");

        let mut big = UndoStack::new();
        let chunk = "x".repeat(60_000);
        for _ in 0..20 {
            big.record(snap(&chunk, 0), EditKind::Boundary);
        }
        assert!(big.bytes <= UNDO_MAX_BYTES, "bytes capped: {}", big.bytes);
        assert!(big.len().0 >= 1);
    }
}
