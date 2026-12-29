//! `Fingerprint`, a tab's file as the pad last saw it.
//!
//! Never: follow a link, write a file, or log.
//! See: docs/features/notes.md

/// A tab's file as the pad last saw it: device, inode, mtime (s, ns) and size, or absent. A
/// symlink is not followed (the file is refused then, and never written).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint(pub Option<(u64, u64, i64, i64, u64)>);

impl Fingerprint {
    pub fn of(state_dir: &std::path::Path, file: &str) -> Fingerprint {
        use std::os::unix::fs::MetadataExt;
        match std::fs::symlink_metadata(state_dir.join(file)) {
            Ok(m) => Fingerprint(Some((m.dev(), m.ino(), m.mtime(), m.mtime_nsec(), m.size()))),
            // Absent, or unreadable: a file that later appears, or is readable, differs.
            Err(_) => Fingerprint(None),
        }
    }
}
