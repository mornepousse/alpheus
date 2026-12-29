//! What the journal view holds and shows: the entries kept, the filter, the scroll window.

use crate::app::center::tabs::journal::scroll::Scroll;
use crate::app::center::tabs::journal::{JournalView, MAX_ENTRIES, held::Held};
use crate::diagnostics::journal::Entry;
use crate::fuzzy;
use ratatui::crossterm::event::KeyCode;

impl JournalView {
    /// The filter, folded once for a whole pass over the entries.
    pub(super) fn needle(&self) -> String {
        if self.filter.is_empty() { String::new() } else { fuzzy::fold_str(&self.filter) }
    }

    /// The entries that pass the filter, oldest first.
    pub fn visible(&self) -> Vec<&Entry> {
        let needle = self.needle();
        self.entries.iter().filter(|h| self.passes(h, &needle)).map(|h| &h.entry).collect()
    }

    /// The cursor a follow read goes on from.
    pub fn last_cursor(&self) -> Option<&str> {
        self.entries.back().map(|h| h.entry.cursor.as_str())
    }

    /// Adds entries at the end, dropping the oldest past `MAX_ENTRIES`. When paused, the window keeps
    /// what it shows and counts the new entries that pass the filter as below it.
    pub(super) fn push(&mut self, entries: Vec<Entry>) {
        let needle = self.needle();
        let batch = entries.len();
        for e in entries {
            self.entries.push_back(Held::new(e));
        }
        while self.entries.len() > MAX_ENTRIES {
            self.entries.pop_front();
        }
        if let Scroll::At(k) = self.scroll {
            // Paused: what is on screen stays where it is. Only the new entries still held count
            // (a batch longer than the buffer pushed some of itself out).
            let kept = batch.min(self.entries.len());
            let shown = self.entries.iter().rev().take(kept).filter(|h| self.passes(h, &needle)).count();
            self.scroll = Scroll::At((k + shown).min(MAX_ENTRIES));
            self.new_below = (self.new_below + shown).min(MAX_ENTRIES);
        }
    }

    /// Moves the window `by` entries towards the past (negative: the present), clamped so that the
    /// oldest entry is the top of a screenful (`rows` entries), never above it.
    pub fn scroll_by(&mut self, by: isize, shown: usize) {
        let now = match self.scroll {
            Scroll::Tail => 0,
            Scroll::At(k) => k,
        };
        let top = shown.saturating_sub(self.page.get().max(1));
        let next = now.saturating_add_signed(by).min(top);
        self.set_offset(next);
    }

    /// Puts the window `k` entries from the newest; 0 is the tail and clears the new-entries count.
    pub(super) fn set_offset(&mut self, k: usize) {
        if k == 0 {
            self.scroll = Scroll::Tail;
            self.new_below = 0;
        } else {
            self.scroll = Scroll::At(k);
        }
    }

    /// A key while the filter is being typed: text, Backspace, Enter keeps it and Esc drops it. The
    /// view goes back to the newest entry, except on a key that edits nothing.
    pub(super) fn edit_filter(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.filter.clear();
                self.filter_editing = false;
            }
            KeyCode::Enter => self.filter_editing = false,
            KeyCode::Backspace => {
                self.filter.pop();
            }
            KeyCode::Char(c) => self.filter.push(c),
            _ => return,
        }
        self.set_offset(0);
    }
}
