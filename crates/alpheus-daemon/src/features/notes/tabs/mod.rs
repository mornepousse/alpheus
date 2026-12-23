//! The pad's tab list: up to nine notes, each a file beside `notes.txt`. Names, numbers, the order
//! of a close's renumbering and the moves between tabs, all pure; the disk is `store/mod.rs`'s.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use alpheus_bar::grid;

/// Tabs the pad holds at most, and so the notes files that exist.
pub(super) const MAX_TABS: usize = 9;
/// Cells a tab's name takes at most in the title row.
pub(super) const NAME_CELLS: u16 = 12;
/// Bytes of a file read to name its tab.
pub(super) const START_BYTES: u64 = 256;
/// The name of a tab with no text.
pub(super) const NEW_NAME: &str = "new";
/// The name of a tab whose file is not ours to read.
pub(super) const READ_ONLY_NAME: &str = "read only";

/// Tab 1's file, as it was before the tabs.
pub(super) const FIRST: &str = "notes.txt";
/// Every tab's file, by number minus one: the one place a notes file name is spelled.
const FILES: [&str; MAX_TABS] =
    [FIRST, "notes-2.txt", "notes-3.txt", "notes-4.txt", "notes-5.txt", "notes-6.txt", "notes-7.txt", "notes-8.txt", "notes-9.txt"];
/// The one slot a closed tab is set aside in.
pub(super) const CLOSED: &str = "notes-closed.txt";
/// The file number of the tab last open, one digit.
pub(super) const CURRENT: &str = "notes-tab";

pub(super) const NINE_TABS: &str = "nine tabs at most";
pub(super) const CONFIRM_CLOSE: &str = "close this tab? ctrl+w again · any other key keeps it";
pub(super) const READ_ONLY_CLOSE: &str = "a read-only tab cannot be closed";
pub(super) const SWITCH_NOT_SAVED: &str = "not saved: the tab stays open";
pub(super) const NOT_KEPT: &str = "the closed tab could not be kept";
pub(super) const NO_CLOSED: &str = "no closed tab to reopen";
pub(super) const NOT_REOPENED: &str = "the closed tab could not be reopened";

/// The file of tab `number` (1 to 9); never a fallback, which would write a tab into tab 1.
pub(super) fn file_of(number: u8) -> Option<&'static str> {
    usize::from(number).checked_sub(1).and_then(|i| FILES.get(i)).copied()
}

/// A line's leading marks, each followed by the blank that sets it apart from a word.
const MARKS: [&str; 4] = ["// ", "# ", "/ ", "! "];

/// What follows a leading box (`[ ]`, `[x]`, `[X]`) when it stands alone as a word.
fn after_box(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?.strip_prefix([' ', 'x', 'X'])?.strip_prefix(']')?;
    (rest.is_empty() || rest.starts_with(' ')).then_some(rest)
}

/// What a line says once its leading spaces and one mark or box are gone.
fn without_mark(line: &str) -> &str {
    let line = line.trim_start_matches(' ');
    if let Some(rest) = after_box(line) {
        return rest;
    }
    for mark in MARKS {
        if let Some(rest) = line.strip_prefix(mark) {
            return rest;
        }
        if line.trim_end() == mark.trim_end() {
            return "";
        }
    }
    line
}

/// The tab's name from the start of its text: its first line with something on it, a mark or box
/// and leading spaces left out, cut to `NAME_CELLS`; `new` when no line has anything.
pub(super) fn name_of(start: &str) -> String {
    start
        .lines()
        .map(|line| without_mark(line).trim())
        .find(|line| !line.is_empty())
        .map_or_else(|| NEW_NAME.to_string(), |line| grid::truncate(line, NAME_CELLS))
}

/// How a span of the tab row is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Current,
    Other,
    Warn,
}

/// A piece of the tab row: a tab's `1 ` or its name, from `column` (the row's start).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) tab: usize,
    pub(super) column: u16,
    pub(super) text: String,
    pub(super) look: Look,
}

/// What the title row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Row {
    /// One tab: the word `Notes`.
    Title,
    /// The tabs, with click targets.
    Tabs(Vec<Span>),
    /// `3/7 courses`: no click target.
    Narrow(String),
}

/// The blanks between two tabs.
const GAP: u16 = 2;
/// The narrowest an other tab's name gets cut before only its digit is left.
const MIN_OTHER: u16 = 3;

/// The row with the others' names cut to `others` cells, or only their digit; its width with it.
fn laid_out(tabs: &Tabs, current_name: &str, others: Option<u16>) -> (Vec<Span>, u16) {
    let mut spans = Vec::with_capacity(tabs.list().len() * 2);
    let mut column = 0u16;
    for (i, tab) in tabs.list().iter().enumerate() {
        let current = i == tabs.current();
        if i > 0 {
            column += GAP;
        }
        let digit_look = if current { Look::Current } else { Look::Other };
        let digit = if current || others.is_some() { format!("{} ", i + 1) } else { (i + 1).to_string() };
        column += grid::text_width(&digit);
        spans.push(Span { tab: i, column: column - grid::text_width(&digit), text: digit, look: digit_look });
        let name = match (current, others) {
            (true, _) => grid::truncate(current_name, NAME_CELLS),
            (false, Some(w)) => grid::truncate(&tab.name, w),
            (false, None) => continue,
        };
        let look = if tab.read_only { Look::Warn } else { digit_look };
        let width = grid::text_width(&name);
        spans.push(Span { tab: i, column, text: name, look });
        column += width;
    }
    (spans, column)
}

/// The title row for `room` cells; the first that fits of: every name whole (12 cells), the others'
/// names cut together (11 down to 3), the others' digits only, then `position/count name`.
pub(super) fn fit(tabs: &Tabs, current_name: &str, room: u16) -> Row {
    if tabs.list().len() < 2 {
        return Row::Title;
    }
    let widths = (MIN_OTHER..NAME_CELLS).rev().map(Some).chain([None]);
    for others in std::iter::once(Some(NAME_CELLS)).chain(widths) {
        let (spans, end) = laid_out(tabs, current_name, others);
        if end <= room {
            return Row::Tabs(spans);
        }
    }
    let text = format!("{}/{} {current_name}", tabs.current() + 1, tabs.list().len());
    Row::Narrow(grid::truncate(&text, room))
}

/// The tab whose span covers `column`, if any.
pub(super) fn tab_at(spans: &[Span], column: u16) -> Option<usize> {
    spans.iter().find(|s| column >= s.column && column < s.column.saturating_add(grid::text_width(&s.text))).map(|s| s.tab)
}

/// What a tab key asks for. `Jump` carries the 1-based position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabMove {
    New,
    Close,
    Next,
    Prev,
    Jump(u8),
    Reopen,
}

/// One tab of the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tab {
    /// Its file's number, 1 to 9: not its position, holes are allowed.
    pub(super) number: u8,
    pub(super) name: String,
    /// Its file is not ours: shown, never closed.
    pub(super) read_only: bool,
}

impl Tab {
    fn fresh(number: u8) -> Tab {
        Tab { number, name: NEW_NAME.to_string(), read_only: false }
    }
}

/// The open tabs, in file order, and the one showing.
#[derive(Debug)]
pub(super) struct Tabs {
    list: Vec<Tab>,
    current: usize,
}

impl Tabs {
    /// Whether there is more than one tab.
    pub(super) fn several(&self) -> bool {
        self.list.len() > 1
    }

    /// Tab 1 alone, empty (tests: production lists tab 1 through `listed`).
    #[cfg(test)]
    pub(super) fn single() -> Tabs {
        Tabs { list: vec![Tab::fresh(1)], current: 0 }
    }

    /// The tabs for the files found: tab 1 always, then each of `numbers` from 1 to 9, sorted, once,
    /// nine at most; the current one is `wanted` when it is listed, else the first.
    pub(super) fn listed(numbers: &[u8], wanted: Option<u8>) -> Tabs {
        let mut all: Vec<u8> = numbers.iter().copied().filter(|n| (1..=9).contains(n)).collect();
        all.push(1);
        all.sort_unstable();
        all.dedup();
        let list: Vec<Tab> = all.into_iter().take(MAX_TABS).map(Tab::fresh).collect();
        let current = wanted.and_then(|w| list.iter().position(|t| t.number == w)).unwrap_or(0);
        Tabs { list, current }
    }

    pub(super) fn list(&self) -> &[Tab] {
        &self.list
    }

    pub(super) fn current(&self) -> usize {
        self.current
    }

    /// The file number of the tab showing.
    pub(super) fn current_number(&self) -> u8 {
        self.list.get(self.current).map_or(1, |t| t.number)
    }

    /// The file name of the tab showing.
    pub(super) fn current_file(&self) -> &'static str {
        file_of(self.current_number()).unwrap_or(FIRST)
    }

    /// The name and read-only state of the tab at `index`, as its text says now.
    pub(super) fn refresh(&mut self, index: usize, name: String, read_only: bool) {
        if let Some(tab) = self.list.get_mut(index) {
            tab.name = name;
            tab.read_only = read_only;
        }
    }

    /// The position after the current one, the last wrapping to the first.
    pub(super) fn next(&self) -> usize {
        if self.current + 1 < self.list.len() { self.current + 1 } else { 0 }
    }

    /// The position before the current one, the first wrapping to the last.
    pub(super) fn prev(&self) -> usize {
        self.current.checked_sub(1).unwrap_or(self.list.len().saturating_sub(1))
    }

    /// The index of the tab at 1-based `position`; none beyond the count.
    pub(super) fn jump(&self, position: u8) -> Option<usize> {
        let index = usize::from(position).checked_sub(1)?;
        (index < self.list.len()).then_some(index)
    }

    /// Show the tab at `index`; out of range is ignored.
    pub(super) fn select(&mut self, index: usize) {
        if index < self.list.len() {
            self.current = index;
        }
    }

    /// The number of a new tab: the one after the last tab's, else the lowest free hole; none at nine.
    pub(super) fn new_number(&self) -> Option<u8> {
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
    pub(super) fn insert(&mut self, number: u8) -> usize {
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
    pub(super) fn close_plan(&self, index: usize) -> Vec<(u8, u8)> {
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
    pub(super) fn remove(&mut self, index: usize) {
        if self.list.len() < 2 || index >= self.list.len() {
            return;
        }
        self.list.remove(index);
        self.current = index.min(self.list.len() - 1);
    }

    /// The tab numbered `from` is now numbered `to` (its file moved).
    pub(super) fn renumbered(&mut self, from: u8, to: u8) {
        if let Some(tab) = self.list.iter_mut().find(|t| t.number == from) {
            tab.number = to;
        }
    }
}

#[cfg(test)]
mod tests;
