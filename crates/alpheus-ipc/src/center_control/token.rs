//! The token that names a window's socket and lock, and the private directory that holds them.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The directory of the sockets and locks: `$XDG_RUNTIME_DIR/alpheus`.
pub fn dir() -> PathBuf {
    alpheus_common::paths::runtime_dir().join("alpheus")
}

/// The socket of the window named `token`.
pub fn socket_path(dir: &Path, token: &str) -> PathBuf {
    dir.join(format!("center-{token}.sock"))
}

/// The busy lock of the window named `token`.
pub fn busy_path(dir: &Path, token: &str) -> PathBuf {
    dir.join(format!("center-{token}.busy"))
}

/// A token is digits, one `-`, digits: at most 24 bytes. Anything else names no path.
pub fn token_ok(t: &str) -> bool {
    let Some((a, b)) = t.split_once('-') else { return false };
    t.len() <= 24 && [a, b].iter().all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}

/// Creates `dir` if need be and keeps it 0700: the sockets and locks are the owner's alone.
pub(super) fn private_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

pub(super) fn bad_token() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "bad token")
}
