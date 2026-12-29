//! `ClipEdit`, a change to the clipboard history the launcher asks for.

/// A change to the clipboard history the launcher asks for: ids only, never text. The model has
/// already applied it to its own rows; the app applies it to the real history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipEdit {
    /// Toggle the entry's pin.
    Pin(u64),
    Delete(u64),
    /// Forget every unpinned entry.
    Clear,
}
