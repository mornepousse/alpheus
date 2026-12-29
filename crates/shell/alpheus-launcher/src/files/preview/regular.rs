//! The bounded read of a regular file, opened without blocking.

use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The regular file at `path`, at most `cap` bytes of it, or `None` when it is not one or cannot be
/// read. Opened without blocking, so a FIFO swapped in after the look cannot hang the loop.
pub(super) fn read_regular(path: &Path, cap: usize) -> Option<Vec<u8>> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(cap as u64).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}
