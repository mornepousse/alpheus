//! `ClipAct`, what Ctrl+K's list asks of a clipboard entry's whole text.

/// Carried with the entry's id: the text stays in the daemon's history until it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipAct {
    /// Typed into the focused window through `type`, once the box has closed.
    Type,
    /// Its lines joined, handed to `copy`.
    CopyLine,
    OpenUrl,
    OpenFolder,
}
