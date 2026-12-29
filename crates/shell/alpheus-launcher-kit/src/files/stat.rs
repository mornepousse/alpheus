//! `Stat`, what a `stat` of a recent entry said, and the real one.

use super::file_facts::FileFacts;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What `stat` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Present(FileFacts),
    /// Not there: the file, or a folder above it, does not exist.
    Missing,
    /// Something else went wrong (a folder one cannot enter, an I/O error): nothing is known, so
    /// the entry is neither dimmed as missing nor given facts.
    Unknown,
}

/// `std::fs::metadata` (follows links: a link to a folder is a folder); only `NotFound` and
/// `NotADirectory` say the file is missing.
pub fn stat_real(path: &Path) -> Stat {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::metadata(path) {
        Ok(m) => Stat::Present(FileFacts { size: m.len(), mtime: m.mtime() }),
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Stat::Missing,
        Err(_) => Stat::Unknown,
    }
}
