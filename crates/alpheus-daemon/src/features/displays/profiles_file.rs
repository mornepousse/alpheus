//! `InvalidFile`: displays.toml read within bounds, and the one log line an invalid file is due.

use alpheus_common::displays::profiles::{self, Profile};
use alpheus_common::files::read::read_bounded;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// A displays.toml parsed past this many bytes hands its parse's peak back to the system.
const RELEASE_AFTER: usize = 8 * 1024;

/// The fingerprint of the invalid displays.toml last logged: one line per change of the file.
#[derive(Debug, Default)]
pub(crate) struct InvalidFile {
    last: Option<u64>,
}

/// displays.toml's profiles, and a fingerprint of the file when it is invalid or unreadable
/// (None when absent or valid). Read through `read_bounded`: whole or refused, and a FIFO never blocks.
pub(crate) fn read_profiles(path: &Path) -> (Vec<Profile>, Option<u64>) {
    read_profiles_with(path, &mut alpheus_paint::memory::release_memory)
}

/// `read_profiles`; `release` runs after a parse of more than `RELEASE_AFTER` bytes.
pub(super) fn read_profiles_with(path: &Path, release: &mut dyn FnMut()) -> (Vec<Profile>, Option<u64>) {
    match read_bounded(path) {
        Ok(text) => {
            let read = if let Ok(p) = profiles::parse(&text) {
                (p, None)
            } else {
                let mut h = DefaultHasher::new();
                text.hash(&mut h);
                (Vec::new(), Some(h.finish()))
            };
            // The parse peaks at many times the file's size; glibc would keep that high-water.
            if text.len() > RELEASE_AFTER {
                drop(text);
                release();
            }
            read
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), None),
        Err(_) => (Vec::new(), Some(0)),
    }
}

impl InvalidFile {
    /// Notes the file's state (`read_profiles`' fingerprint); true when its line is due.
    pub(crate) fn note(&mut self, invalid: Option<u64>) -> bool {
        let due = invalid.is_some() && invalid != self.last;
        self.last = invalid;
        due
    }
}
