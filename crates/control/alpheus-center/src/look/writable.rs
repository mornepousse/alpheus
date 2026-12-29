//! `Where` a choice of the Theme tab is kept: theme.toml when it may be written, else the daemon's settings.
//!
//! Never:
//! - open `theme.toml` to find out whether it is writable (`access(2)` only, so no inotify event
//!   wakes the daemon's watch).

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use alpheus_common::theme::settings::THEME_FILE;

/// Where a choice of the Appearance tab is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    ThemeToml,
    /// `theme.toml` cannot be written: the daemon keeps the choice in its settings file.
    Saved,
}

/// Whether `path` may be written by us (`access(2)`: nothing is opened).
fn may_write(path: &Path) -> bool {
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: `c` is a valid NUL-terminated path that outlives the call.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// Where a write of `dir`'s theme.toml would go: the file when its canonical target (a link
/// followed) may be written, or, when there is no file yet, the nearest folder that exists above it.
pub fn writable(dir: &Path) -> Where {
    let link = dir.join(THEME_FILE);
    let probe = match std::fs::canonicalize(&link) {
        Ok(target) => target,
        Err(_) => dir.ancestors().find(|d| d.exists()).unwrap_or(dir).to_path_buf(),
    };
    if may_write(&probe) { Where::ThemeToml } else { Where::Saved }
}
