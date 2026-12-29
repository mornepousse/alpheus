//! What the notification panel lets the selection rest on.

/// What can be selected, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Card,
    /// The n-th of `Center::history()`.
    Entry(usize),
    Dnd,
    Clear,
}
