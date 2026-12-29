//! `Flat`, a row of the flat search.

/// One row of the flat search: an entry, or one of its fixed choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flat {
    pub entry: usize,
    /// An index into the entry's `Choices::Fixed`.
    pub choice: Option<usize>,
}
