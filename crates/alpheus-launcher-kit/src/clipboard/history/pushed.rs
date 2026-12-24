//! `Pushed`, what a copy offered to the clipboard history became.

/// What `push` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pushed {
    Added(u64),
    Moved(u64),
    Skipped,
}
