//! `FileAction`, what a file row does.

/// What a file row does (`row_action::RowAction` names them for the keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Open,
    OpenFolder,
    CopyPath,
    CopyName,
    /// The `n`th `[[file_actions]]` entry.
    User(usize),
}
