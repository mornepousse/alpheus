//! `Item`, a row of the root: a tool or a category.

/// A row of the root: a category or an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Category(usize),
    Entry(usize),
}
