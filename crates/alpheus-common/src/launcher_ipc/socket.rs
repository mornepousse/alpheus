//! The launcher socket's name and its path: built here, so the client and the server cannot drift.

use std::path::{Path, PathBuf};

pub const SOCKET_NAME: &str = "alpheus-launcher.sock";

pub fn socket_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join(SOCKET_NAME)
}
