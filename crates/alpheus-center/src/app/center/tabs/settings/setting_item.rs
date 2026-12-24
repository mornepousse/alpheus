//! `SettingItem`, a row of the Settings tab.

/// A focusable row of the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingItem {
    /// A key's own row, by its path.
    Row(&'static str),
    /// One entry of a list row (a word of a fixed list, a string of a free one), by position.
    Entry(&'static str, usize),
    /// `Add…` under a free list.
    Add(&'static str),
    ResetPage,
    ShowToml,
}
