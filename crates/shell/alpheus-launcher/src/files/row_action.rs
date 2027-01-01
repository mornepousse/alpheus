//! `RowAction`, what a file or symbol row can do.

/// What a file row can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Open,
    OpenFolder,
    CopyPath,
    CopyName,
    /// Quick Look on the row.
    Preview,
    /// The `n`th `[[file_actions]]` entry.
    User(u8),
    /// A symbol's own: copied (Enter), its name copied (Ctrl+Enter), typed (Shift+Enter).
    SymbolCopy,
    SymbolCopyName,
    SymbolType,
    /// A clipboard history row's own: restored to clipboard (Enter) or sent to Notes (Ctrl+Enter / Ctrl+K).
    ClipCopy,
    ClipToNotes,
}
