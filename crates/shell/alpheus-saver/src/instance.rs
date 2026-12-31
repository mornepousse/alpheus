//! Single-instance lock via exclusive `flock` on `$XDG_RUNTIME_DIR/alpheus/saver.pid`.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use alpheus_common::paths::{dir_is_ours, euid};

pub const DIR: &str = "alpheus";
pub const FILE: &str = "saver.pid";

/// Outcome of claiming the screensaver's single-instance lock.
pub enum Instance {
    /// Held by this process until dropped.
    Mine(File),
    /// Another `alpheus-saver` already holds the lock.
    Taken,
    /// Could not inspect or open the lock file; fixed reason word.
    Failed(&'static str),
}

/// `runtime/alpheus/saver.pid`.
pub fn path(runtime: &Path) -> PathBuf {
    runtime.join(DIR).join(FILE)
}

fn file_is_ours(file: &File) -> Result<(), &'static str> {
    let meta = file.metadata().map_err(|_| "lock file unreadable")?;
    if !meta.file_type().is_file() {
        Err("lock file is not a regular file")
    } else if meta.uid() != euid() {
        Err("lock file is not ours")
    } else if meta.mode() & 0o077 != 0 {
        Err("lock file is open to others")
    } else {
        Ok(())
    }
}

/// Claims the exclusive lock file without blocking.
pub fn claim(path: &Path) -> Instance {
    if let Some(dir) = path.parent() {
        let made =
            dir_is_ours(dir).and_then(|()| DirBuilder::new().recursive(true).mode(0o700).create(dir)).and_then(|()| dir_is_ours(dir));
        if made.is_err() {
            return Instance::Failed("runtime directory unavailable");
        }
    }
    let Ok(mut file) = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    else {
        return Instance::Failed("lock file cannot be opened");
    };
    if let Err(why) = file_is_ours(&file) {
        return Instance::Failed(why);
    }
    // SAFETY: `file` owns a valid open descriptor for the duration of `flock(2)`.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let err = io::Error::last_os_error();
        return if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            Instance::Taken
        } else {
            Instance::Failed("lock file cannot be locked")
        };
    }
    let _ = file.set_len(0).and_then(|()| file.write_all(format!("{}\n", std::process::id()).as_bytes()));
    Instance::Mine(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn path_lives_under_alpheus_in_runtime_dir() {
        assert_eq!(path(Path::new("/run/user/1000")), PathBuf::from("/run/user/1000/alpheus/saver.pid"));
    }

    #[test]
    fn only_one_saver_holds_the_lock() {
        let dir = TempPath::dir("saver-instance");
        let lock_path = path(&dir);
        let first = claim(&lock_path);
        assert!(matches!(first, Instance::Mine(_)));
        assert!(matches!(claim(&lock_path), Instance::Taken));
        drop(first);
        assert!(matches!(claim(&lock_path), Instance::Mine(_)));
    }
}
