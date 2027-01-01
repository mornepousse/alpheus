//! The pad's tab list: up to nine notes, each a file beside `notes.txt`. Names, numbers, the order
//! of a close's renumbering and the moves between tabs, all pure; the disk is `disk/store.rs`'s.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use crate::tabs::files::{FIRST, MAX_TABS, file_of};
use crate::tabs::tab::Tab;

/// The open tabs, in file order, and the one showing.
#[derive(Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    current: usize,
}

impl Tabs {
    /// Whether there is more than one tab.
    pub fn several(&self) -> bool {
        self.list.len() > 1
    }

    /// Tab 1 alone, empty (tests: production lists tab 1 through `listed`).
    #[cfg(test)]
    pub fn single() -> Tabs {
        Tabs { list: vec![Tab::fresh(1)], current: 0 }
    }

    /// The tabs for the files found: tab 1 always, then each of `numbers` from 1 to 9, sorted, once,
    /// nine at most; the current one is `wanted` when it is listed, else the first.
    pub fn listed(numbers: &[u8], wanted: Option<u8>) -> Tabs {
        let mut all: Vec<u8> = numbers.iter().copied().filter(|n| (1..=9).contains(n)).collect();
        all.push(1);
        all.sort_unstable();
        all.dedup();
        let list: Vec<Tab> = all.into_iter().take(MAX_TABS).map(Tab::fresh).collect();
        let current = wanted.and_then(|w| list.iter().position(|t| t.number == w)).unwrap_or(0);
        Tabs { list, current }
    }

    pub fn list(&self) -> &[Tab] {
        &self.list
    }

    pub fn current(&self) -> usize {
        self.current
    }

    /// The file number of the tab showing.
    pub fn current_number(&self) -> u8 {
        self.list.get(self.current).map_or(1, |t| t.number)
    }

    /// The file name of the tab showing.
    pub fn current_file(&self) -> &'static str {
        file_of(self.current_number()).unwrap_or(FIRST)
    }

    /// The name and read-only state of the tab at `index`, as its text says now.
    pub fn refresh(&mut self, index: usize, name: String, read_only: bool) {
        if let Some(tab) = self.list.get_mut(index) {
            tab.name = name;
            tab.read_only = read_only;
        }
    }

    /// The position after the current one, the last wrapping to the first.
    pub fn next(&self) -> usize {
        if self.current + 1 < self.list.len() { self.current + 1 } else { 0 }
    }

    /// The position before the current one, the first wrapping to the last.
    pub fn prev(&self) -> usize {
        self.current.checked_sub(1).unwrap_or_else(|| self.list.len().saturating_sub(1))
    }

    /// The index of the tab at 1-based `position`; none beyond the count.
    pub fn jump(&self, position: u8) -> Option<usize> {
        let index = usize::from(position).checked_sub(1)?;
        (index < self.list.len()).then_some(index)
    }

    /// Show the tab at `index`; out of range is ignored.
    pub fn select(&mut self, index: usize) {
        if index < self.list.len() {
            self.current = index;
        }
    }

    /// The number of a new tab: the one after the last tab's, else the lowest free hole; none at nine.
    pub fn new_number(&self) -> Option<u8> {
        if self.list.len() >= MAX_TABS {
            return None;
        }
        let last = self.list.last().map_or(0, |t| t.number);
        if usize::from(last) < MAX_TABS {
            return Some(last + 1);
        }
        (1..=9).find(|n| !self.list.iter().any(|t| t.number == *n))
    }

    /// A tab named `new` for `number`, at its sorted place; the tab showing stays the same tab. Its
    /// index.
    pub fn insert(&mut self, number: u8) -> usize {
        let at = self.list.iter().position(|t| t.number > number).unwrap_or(self.list.len());
        self.list.insert(at, Tab::fresh(number));
        if at <= self.current {
            self.current += 1;
        }
        at
    }

    /// The renames a close of the tab at `index` asks for, `(from, to)` in ascending order: each
    /// later tab takes the lowest number free below it. A read-only tab never moves, and the walk goes
    /// on after it, from the number following its own.
    pub fn close_plan(&self, index: usize) -> Vec<(u8, u8)> {
        let Some(closed) = self.list.get(index) else { return Vec::new() };
        let mut target = closed.number;
        let mut plan = Vec::new();
        for tab in self.list.iter().skip(index + 1) {
            if !tab.read_only && tab.number > target {
                plan.push((tab.number, target));
                target += 1;
            } else {
                target = tab.number.saturating_add(1);
            }
        }
        plan
    }

    /// Drop the tab at `index`; the only tab stays. The tab that took its place shows, else the new last.
    pub fn remove(&mut self, index: usize) {
        if self.list.len() < 2 || index >= self.list.len() {
            return;
        }
        self.list.remove(index);
        self.current = index.min(self.list.len() - 1);
    }

    /// The tab numbered `from` is now numbered `to` (its file moved).
    pub fn renumbered(&mut self, from: u8, to: u8) {
        if let Some(tab) = self.list.iter_mut().find(|t| t.number == from) {
            tab.number = to;
        }
    }

    /// Marks every tab whose file number is in `numbers` as pinned.
    pub fn set_pins(&mut self, numbers: &[u8]) {
        for tab in &mut self.list {
            tab.pinned = numbers.contains(&tab.number);
        }
    }

    /// Sorted file numbers of every pinned tab.
    pub fn pinned_numbers(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.list.iter().filter(|t| t.pinned).map(|t| t.number).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether the currently showing tab is pinned.
    pub fn current_pinned(&self) -> bool {
        self.list.get(self.current).is_some_and(|t| t.pinned)
    }

    /// Toggles pinned state on the currently showing tab; returns its new pinned state.
    pub fn toggle_pin_current(&mut self) -> bool {
        if let Some(tab) = self.list.get_mut(self.current) {
            tab.pinned = !tab.pinned;
            tab.pinned
        } else {
            false
        }
    }

    /// Updates summary metadata (and search body if already hydrated) for tab `index`.
    pub fn refresh_meta(&mut self, index: usize, text: &str) {
        if let Some(tab) = self.list.get_mut(index) {
            tab.apply_meta(text);
            if tab.search_body.is_some() {
                tab.search_body = Some(text.to_lowercase());
            }
        }
    }

    /// Stores the full text for global search on tab `index` and refreshes its metadata.
    pub fn hydrate(&mut self, index: usize, text: &str) {
        if let Some(tab) = self.list.get_mut(index) {
            tab.apply_meta(text);
            tab.search_body = Some(text.to_lowercase());
        }
    }

    /// Drops on-demand search bodies when the sidebar closes.
    pub fn clear_search_bodies(&mut self) {
        for tab in &mut self.list {
            tab.search_body = None;
        }
    }

    /// Finds a tab matching `target` by title (case-insensitive exact match on tab name or
    /// `name_of(target)`, then unique prefix match).
    pub fn find_by_title(&self, target: &str) -> Option<usize> {
        let want = target.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        let short = crate::tabs::name::name_of(target).to_lowercase();
        if let Some(i) = self.list.iter().position(|t| {
            let n = t.name.to_lowercase();
            n == want || n == short
        }) {
            return Some(i);
        }
        let mut prefix_matches = self.list.iter().enumerate().filter(|(_, t)| t.name.to_lowercase().starts_with(&want));
        let first = prefix_matches.next().map(|(i, _)| i)?;
        prefix_matches.next().is_none().then_some(first)
    }
}
