//! `FileKind`, whether a recent entry is a file or a folder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    File,
    Folder,
}
