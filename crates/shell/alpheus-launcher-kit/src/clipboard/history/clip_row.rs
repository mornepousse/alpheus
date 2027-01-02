//! `ClipRow`, a row of the clipboard history for the launcher: a preview, never the whole text.

use alpheus_ipc::launcher_ipc::scrub::wipe;
use std::fmt;

/// A row for the launcher: a clean one-line preview, never the whole text.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipRow {
    pub id: u64,
    pub preview: String,
    /// The first non-blank line, folded: what the row shows (the launcher's row).
    pub first: String,
    /// The lines after `first` (trailing blank ones not counted): the row's dim `+N lines`.
    pub more_lines: usize,
    /// The text holds a line break, a trailing one included: such an entry is never typed.
    pub line_break: bool,
    pub pinned: bool,
}

impl fmt::Debug for ClipRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClipRow").field("id", &self.id).field("pinned", &self.pinned).finish()
    }
}

impl Drop for ClipRow {
    fn drop(&mut self) {
        wipe(&mut self.preview);
        wipe(&mut self.first);
    }
}
