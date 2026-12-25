//! One locker at a time, by an exclusive `flock` on a pid file under `$XDG_RUNTIME_DIR`.
//!
//! The file is `$XDG_RUNTIME_DIR/alpheus/lock.pid`,
//! held while the locker lives and released by the kernel when it ends, even killed. A second
//! `alpheus-lock` (hypridle's `lock_cmd` run again, a key pressed twice) finds it held and exits 0
//! at once: the session is already locked.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use alpheus_common::paths::dir_is_ours;

pub const DIR: &str = "alpheus";
pub const FILE: &str = "lock.pid";

pub enum Instance {
    /// Ours: keep it alive until exit (the lock goes with the descriptor).
    Mine(File),
    /// Another alpheus-lock holds it.
    Taken,
    /// Could not tell (no runtime directory, a permission): the caller locks anyway (fail secure).
    Failed(String),
}

/// The opened file itself (fstat, so no race with the path): a regular file, ours, closed to group
/// and others.
fn file_is_ours(file: &File) -> Result<(), &'static str> {
    let meta = file.metadata().map_err(|_| "cannot be inspected")?;
    // SAFETY: geteuid(2) cannot fail.
    let euid = unsafe { libc::geteuid() };
    if !meta.file_type().is_file() {
        Err("not a regular file")
    } else if meta.uid() != euid {
        Err("not ours")
    } else if meta.mode() & 0o077 != 0 {
        Err("open to others")
    } else {
        Ok(())
    }
}

/// `runtime/alpheus/lock.pid`.
pub fn path(runtime: &Path) -> PathBuf {
    runtime.join(DIR).join(FILE)
}

/// Claims the lock file. Only a lock held on a file that is unmistakably ours reads as `Taken`:
/// anything unexpected (a directory or file that is a symlink, someone else's, open to group or
/// others, not a regular file) is `Failed`, and the caller locks anyway. A stray `flock` on a
/// suspicious path must never make a locker exit without locking.
pub fn claim(path: &Path) -> Instance {
    if let Some(dir) = path.parent() {
        let made =
            dir_is_ours(dir).and_then(|()| DirBuilder::new().recursive(true).mode(0o700).create(dir)).and_then(|()| dir_is_ours(dir));
        // dir_is_ours words its error with the path: only a fixed word reaches the log.
        if made.is_err() {
            return Instance::Failed("the runtime directory cannot be used".into());
        }
    }
    // O_NOFOLLOW: a symlink fails to open (ELOOP). O_NONBLOCK: a FIFO or a device never blocks
    // the open; the checks below refuse them. std adds O_CLOEXEC.
    let mut file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(f) => f,
        Err(e) => return Instance::Failed(format!("lock file cannot be opened: {e}")),
    };
    if let Err(why) = file_is_ours(&file) {
        return Instance::Failed(format!("lock file {why}"));
    }
    // SAFETY: flock(2) on a descriptor `file` owns for the whole call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let err = io::Error::last_os_error();
        return if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            Instance::Taken
        } else {
            Instance::Failed(format!("lock file cannot be locked: {err}"))
        };
    }
    // The pid is for a person reading the file; nothing reads it back.
    let _ = file.set_len(0).and_then(|()| file.write_all(format!("{}\n", std::process::id()).as_bytes()));
    Instance::Mine(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("alpheus-lock-instance-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_lock_file_lives_under_the_runtime_directory() {
        assert_eq!(path(Path::new("/run/user/1000")), PathBuf::from("/run/user/1000/alpheus/lock.pid"));
    }

    #[test]
    fn only_one_locker_at_a_time() {
        let runtime = scratch("one");
        let p = path(&runtime);
        let first = claim(&p);
        assert!(matches!(first, Instance::Mine(_)), "the first claim holds it");
        assert!(matches!(claim(&p), Instance::Taken), "a second claim finds it held");
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.trim(), std::process::id().to_string());
        drop(first);
        // Other tests of this binary fork children; one may briefly share the description (fork
        // without exec), so the release can lag by a few milliseconds.
        let mut again = claim(&p);
        for _ in 0..100 {
            if matches!(again, Instance::Mine(_)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            again = claim(&p);
        }
        assert!(matches!(again, Instance::Mine(_)), "released when its holder ends");
        let _ = std::fs::remove_dir_all(&runtime);
    }

    #[test]
    fn an_unusable_runtime_directory_is_a_failure_not_a_lock() {
        let got = claim(Path::new("/proc/alpheus-lock-no/alpheus/lock.pid"));
        assert!(matches!(got, Instance::Failed(ref m) if m.contains("runtime directory") && !m.contains("/proc")));
    }

    #[test]
    fn the_directory_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let runtime = scratch("mode");
        let _held = claim(&path(&runtime));
        let mode = std::fs::metadata(runtime.join(DIR)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&runtime);
    }

    /// The held descriptor never reaches an exec'd program (std opens with O_CLOEXEC). The
    /// authentication children are forked without exec: `auth::fork_child` closes it there.
    #[test]
    fn the_lock_descriptor_is_close_on_exec() {
        let runtime = scratch("cloexec");
        let Instance::Mine(file) = claim(&path(&runtime)) else { panic!("not claimed") };
        // SAFETY: fcntl(2) F_GETFD on a descriptor `file` owns.
        let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0, "flags {flags}");
        let _ = std::fs::remove_dir_all(&runtime);
    }

    /// `runtime/alpheus` made by hand with `mode` (chmod, past the umask).
    fn private_dir(runtime: &Path, mode: u32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = runtime.join(DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        dir
    }

    /// An exclusive flock on `p`, held by another open file description (as another locker would).
    fn hold(p: &Path) -> File {
        let f = File::open(p).unwrap();
        // SAFETY: flock(2) on a descriptor `f` owns.
        assert_eq!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
        f
    }

    fn is_failed(i: &Instance) -> bool {
        matches!(i, Instance::Failed(_))
    }

    #[test]
    fn a_symlinked_lock_file_is_a_failure() {
        let runtime = scratch("link-file");
        let dir = private_dir(&runtime, 0o700);
        let target = runtime.join("elsewhere");
        std::fs::write(&target, b"").unwrap();
        // Private, so only O_NOFOLLOW refuses it (not the mode check).
        std::fs::set_permissions(&target, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&target, dir.join(FILE)).unwrap();
        let _other = hold(&target);
        assert!(is_failed(&claim(&path(&runtime))), "a symlink is never followed, nor its holder trusted");
        let _ = std::fs::remove_dir_all(&runtime);
    }

    #[test]
    fn a_symlinked_directory_is_a_failure() {
        let runtime = scratch("link-dir");
        std::fs::create_dir_all(runtime.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(runtime.join("elsewhere"), runtime.join(DIR)).unwrap();
        assert!(is_failed(&claim(&path(&runtime))));
        let _ = std::fs::remove_dir_all(&runtime);
    }

    #[test]
    fn a_fifo_is_a_failure() {
        let runtime = scratch("fifo");
        let dir = private_dir(&runtime, 0o700);
        let fifo = std::ffi::CString::new(dir.join(FILE).into_os_string().into_encoded_bytes()).unwrap();
        // SAFETY: mkfifo(3) with a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert!(is_failed(&claim(&path(&runtime))));
        let _ = std::fs::remove_dir_all(&runtime);
    }

    #[test]
    fn a_lock_file_open_to_others_is_a_failure() {
        use std::os::unix::fs::PermissionsExt;
        let runtime = scratch("file-mode");
        let dir = private_dir(&runtime, 0o700);
        std::fs::write(dir.join(FILE), b"").unwrap();
        std::fs::set_permissions(dir.join(FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(is_failed(&claim(&path(&runtime))));
        let _ = std::fs::remove_dir_all(&runtime);
    }

    #[test]
    fn a_directory_open_to_others_is_a_failure() {
        let runtime = scratch("dir-mode");
        private_dir(&runtime, 0o755);
        assert!(is_failed(&claim(&path(&runtime))));
        let _ = std::fs::remove_dir_all(&runtime);
    }

    /// The fail-open case: a lock held on a file that fails the checks never reads as "another
    /// locker holds it" (which would exit 0 without locking); it is a failure, and the caller locks.
    #[test]
    fn a_held_lock_on_a_suspicious_file_still_locks() {
        use std::os::unix::fs::PermissionsExt;
        let runtime = scratch("held-foreign");
        let dir = private_dir(&runtime, 0o700);
        std::fs::write(dir.join(FILE), b"").unwrap();
        std::fs::set_permissions(dir.join(FILE), std::fs::Permissions::from_mode(0o666)).unwrap();
        let _other = hold(&dir.join(FILE));
        assert!(is_failed(&claim(&path(&runtime))), "not Taken: the session must still lock");
        let _ = std::fs::remove_dir_all(&runtime);
    }
}
