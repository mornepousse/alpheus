//! `RecentFile`, one recent file or folder and what is known of it.

use super::file_facts::FileFacts;
use super::file_kind::FileKind;

/// One recent file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFile {
    /// Absolute, UTF-8, at most `xbel::MAX_PATH` bytes.
    pub path: String,
    /// As written in the xbel (the thumbnail's hash is taken over it).
    pub href: String,
    /// The later of `modified` and `visited`, Unix seconds.
    pub recency: i64,
    pub kind: FileKind,
    pub mime: Option<String>,
    /// On a network or FUSE mount: never stat'ed, never read.
    pub remote: bool,
    /// Local and gone.
    pub missing: bool,
    pub facts: Option<FileFacts>,
}

impl RecentFile {
    /// The last component; `/` for the root.
    pub fn name(&self) -> &str {
        let t = self.path.trim_end_matches('/');
        if t.is_empty() { &self.path } else { t.rsplit_once('/').map_or(t, |(_, n)| n) }
    }

    /// The folder holding it; `/` for a top-level entry or the root.
    pub fn parent(&self) -> &str {
        let t = self.path.trim_end_matches('/');
        match t.rsplit_once('/') {
            Some((head, _)) if !head.is_empty() => head,
            _ => "/",
        }
    }
}
