//! The notes files' names: nine tabs at most, nine files, the closed tab's slot and the last tab's number.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

/// Tabs the pad holds at most, and so the notes files that exist.
pub const MAX_TABS: usize = 9;

/// Tab 1's file, as it was before the tabs.
pub const FIRST: &str = "notes.txt";
/// Every tab's file, by number minus one: the one place a notes file name is spelled.
const FILES: [&str; MAX_TABS] =
    [FIRST, "notes-2.txt", "notes-3.txt", "notes-4.txt", "notes-5.txt", "notes-6.txt", "notes-7.txt", "notes-8.txt", "notes-9.txt"];
/// The one slot a closed tab is set aside in.
pub const CLOSED: &str = "notes-closed.txt";
/// The file number of the tab last open, one digit.
pub const CURRENT: &str = "notes-tab";
/// The file numbers of pinned tabs, space-separated digits.
pub const PINS: &str = "notes-pins";

/// The file of tab `number` (1 to 9); never a fallback, which would write a tab into tab 1.
pub fn file_of(number: u8) -> Option<&'static str> {
    usize::from(number).checked_sub(1).and_then(|i| FILES.get(i)).copied()
}
