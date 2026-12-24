//! `StatFs`, `statvfs(3)` made injectable.

use alpheus_base::sys::calls::FsBlocks;
use std::path::Path;

/// `statvfs(3)`, injectable: tests never ask the real filesystem.
pub type StatFs = fn(&Path) -> Option<FsBlocks>;
