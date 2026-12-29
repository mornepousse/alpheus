//! `RowId`, what a row of the list is.

/// A row's identity, stable while the rows around it change: the question and the selection
/// follow it, never an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    Category(usize),
    Entry(usize),
    /// A choice of the entry: an index into its fixed choices or into the lines read.
    Choice(usize, usize),
    /// The prompt row of the entry.
    Prompt(usize),
    /// A key binding of the Keybindings level: an index into `Binds::binds`.
    Bind(usize),
}
