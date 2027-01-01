//! `Tab`, one tab of the row.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use crate::tabs::name::NEW_NAME;
use crate::text::summary::summarize;

/// One tab of the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// Its file's number, 1 to 9: not its position, holes are allowed.
    pub number: u8,
    pub name: String,
    /// Its file is not ours: shown, never closed.
    pub read_only: bool,
    /// Whether the user pinned this tab (shown first in the sidebar and marked `★`).
    pub pinned: bool,
    /// One-line body snippet shown under the title in the sidebar.
    pub preview: String,
    /// Unique lowercase `#tags` extracted from the note (without leading `#`).
    pub tags: Vec<String>,
    /// Number of unchecked `[ ] ` checklist items.
    pub open_tasks: usize,
    /// Number of checked `[x] ` checklist items.
    pub done_tasks: usize,
    /// Lowercased full body loaded on demand while the sidebar is open for global search.
    pub search_body: Option<String>,
}

impl Tab {
    pub(super) fn fresh(number: u8) -> Tab {
        Tab {
            number,
            name: NEW_NAME.to_string(),
            read_only: false,
            pinned: false,
            preview: String::new(),
            tags: Vec::new(),
            open_tasks: 0,
            done_tasks: 0,
            search_body: None,
        }
    }

    /// Updates summary metadata (`preview`, `tags`, checklist counts) from `text`.
    pub fn apply_meta(&mut self, text: &str) {
        let meta = summarize(text);
        self.preview = meta.preview;
        self.tags = meta.tags;
        self.open_tasks = meta.open_tasks;
        self.done_tasks = meta.done_tasks;
    }
}
