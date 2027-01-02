//! `RowAction`, what a line of Ctrl+K's list does.

/// What a row can do.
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
    /// The clipboard entry's whole text, typed (Shift+Enter), flattened, or opened.
    ClipType,
    ClipCopyLine,
    ClipOpenUrl,
    ClipOpenFolder,
    /// An app's own: its main Exec (Enter), its `n`th `.desktop` action, in the terminal, its
    /// `Exec` line copied.
    AppOpen,
    AppDesktop(usize),
    AppTerminal,
    AppCopyExec,
    /// A window's own.
    WindowFocus,
    WindowCopyClass,
    WindowCopyTitle,
}
