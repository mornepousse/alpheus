//! Where the Wi-Fi QR program is: the one lookup of the daemon and the control center.
//!
//! The program belongs to the guard group, so it may be installed apart from those that start it.

use std::path::{Path, PathBuf};

/// The Wi-Fi QR program.
pub const PROGRAM: &str = "alpheus-wifi-qr";

/// The QR program: in the first of `path_dirs` (`$PATH`'s) that has it, else in the folder of the
/// running program `beside`. `is_file` is the only question asked of the disk; an empty `beside`
/// (no executable path) has no folder.
pub fn wifi_qr_program(path_dirs: &[PathBuf], beside: &Path, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let dirs = path_dirs.iter().map(PathBuf::as_path).chain(beside.parent());
    // The path goes into an argv as text: one that is not UTF-8 is no program to start.
    dirs.map(|dir| dir.join(PROGRAM)).find(|p| p.to_str().is_some() && is_file(p))
}
