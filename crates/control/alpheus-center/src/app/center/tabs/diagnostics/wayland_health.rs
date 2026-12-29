//! `WaylandHealth`, whether the Wayland socket of the environment answers.

use alpheus_common::text::clean_line;
use std::ffi::OsString;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

/// How the session's Wayland socket looks from here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandHealth {
    Unset,
    /// Set to this name, but no socket there.
    Missing(String),
    Reachable(String),
}

/// Connects to `path` and closes at once: nothing is ever written to a compositor.
pub(super) fn socket_answers(path: &Path) -> bool {
    UnixStream::connect(path).is_ok()
}

/// Whether `WAYLAND_DISPLAY` is set and names a socket: an absolute path as it is, a name inside
/// `XDG_RUNTIME_DIR`. `var` gives the environment (the process's own, in the worker).
pub(super) fn wayland_health(var: &dyn Fn(&str) -> Option<OsString>) -> WaylandHealth {
    let name = match var("WAYLAND_DISPLAY") {
        Some(name) if !name.is_empty() => name,
        _ => return WaylandHealth::Unset,
    };
    let shown = clean_line(&name.to_string_lossy(), 64);
    let path = if Path::new(&name).is_absolute() {
        PathBuf::from(&name)
    } else {
        match var("XDG_RUNTIME_DIR") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir).join(&name),
            _ => return WaylandHealth::Missing(shown),
        }
    };
    match std::fs::metadata(path) {
        Ok(m) if m.file_type().is_socket() => WaylandHealth::Reachable(shown),
        _ => WaylandHealth::Missing(shown),
    }
}
