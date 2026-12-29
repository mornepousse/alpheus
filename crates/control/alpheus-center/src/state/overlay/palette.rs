//! `Palette`, the open command palette: its query and the selected row.

/// The command palette's state: the text typed and the entry under the cursor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Palette {
    pub query: String,
    pub selected: usize,
}
