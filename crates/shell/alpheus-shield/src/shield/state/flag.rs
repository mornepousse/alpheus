//! The flag file's reading: on, off, or unknown.

use std::path::Path;

/// The flag's existence: `Some(true)` while it exists, `Some(false)` when it does not, None when it
/// cannot be told (any error but "not found": never "off" on a guess).
pub fn read_flag(flag: &Path) -> Option<bool> {
    // `metadata` follows a link: a regular file (or a link to one) is on; nothing there, or a dangling
    // link, is off; a directory or anything else there, or an error, is unknown (never "on" by a guess).
    match std::fs::metadata(flag) {
        Ok(metadata) => {
            if metadata.is_file() {
                Some(true)
            } else {
                None
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}
