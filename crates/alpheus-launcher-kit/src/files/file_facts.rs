//! `FileFacts`, what a `stat` told of a recent entry.

/// What `stat` said of an entry that is local and present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    pub size: u64,
    pub mtime: i64,
}
