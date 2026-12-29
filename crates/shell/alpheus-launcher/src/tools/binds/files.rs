//! `Files`, how the parser reads the disk.

use std::path::{Path, PathBuf};

/// The seam to the disk. `read` gives at most `max` bytes of the file's text, None when it cannot
/// be read; `list` gives a folder's entries, sorted.
pub trait Files {
    fn read(&self, path: &Path, max: usize) -> Option<String>;
    fn list(&self, dir: &Path) -> Vec<PathBuf>;
}
