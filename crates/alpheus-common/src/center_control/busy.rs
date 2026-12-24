//! `Busy`, the lock a managed window holds while a child tool runs, and the daemon's question.

use super::token::{bad_token, busy_path, private_dir, token_ok};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The lock held while a child tool runs: dropping it (or the process ending) frees it.
pub struct Busy {
    _file: File,
}

impl Busy {
    /// Takes `flock(LOCK_EX)` on the busy file of `token` in `dir`, creating it. Fails when
    /// something already holds it.
    pub fn hold(dir: &Path, token: &str) -> io::Result<Busy> {
        if !token_ok(token) {
            return Err(bad_token());
        }
        private_dir(dir)?;
        let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(busy_path(dir, token))?;
        // SAFETY: flock(2) on a descriptor `file` owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Busy { _file: file })
    }
}

/// Whether the window of `token` holds its busy lock: one open and one nonblocking shared lock,
/// released at once. No file, or a bad token, is not busy.
pub fn is_busy(dir: &Path, token: &str) -> bool {
    if !token_ok(token) {
        return false;
    }
    let Ok(file) = File::open(busy_path(dir, token)) else { return false };
    // SAFETY: flock(2) on a descriptor `file` owns; closing it drops the lock.
    let r = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
    r != 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
}
