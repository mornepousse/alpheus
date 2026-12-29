//! The lock's password buffer: the common one at the wire's capacity.
//!
//! It says a once-only word when the kernel refuses to lock it in memory.
//!
//! See: docs/features/lock.md

use crate::log;
use std::sync::atomic::{AtomicBool, Ordering};

pub use alpheus_common::secret::buffer::wipe_bytes;

/// Bytes a password may take; the wire refuses anything longer (`wire::header`).
pub const CAPACITY: usize = 1024;

/// The password's buffer: a refused attempt is never sent cut short, a longer key is refused whole.
pub type Secret = alpheus_common::secret::buffer::Secret<CAPACITY>;

/// Set once this process has said its buffer is not locked in memory.
static REPORTED: AtomicBool = AtomicBool::new(false);

/// A fresh, empty buffer, locked in RAM when the kernel allows it. A refusal (RLIMIT_MEMLOCK)
/// never stops the lock: it is logged once per process and the buffer works unlocked.
pub fn new_secret() -> Secret {
    let secret = Secret::new();
    if !secret.is_locked() && first_refusal(&REPORTED) {
        log::write("the password buffer is not locked in memory");
    }
    secret
}

/// True the first time only: a refused `mlock` is logged once per process, not once per buffer.
fn first_refusal(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refused mlock never stops the lock: it is said once per process, then the buffer works
    /// unlocked.
    #[test]
    fn a_refused_mlock_is_reported_once() {
        let flag = AtomicBool::new(false);
        assert!(first_refusal(&flag));
        assert!(!first_refusal(&flag));
        assert!(!first_refusal(&flag));
    }

    const REFUSED_CHILD: &str = "ALPHEUS_LOCK_TEST_MLOCK_REFUSED";

    /// The refusal path for real: this test binary again, with RLIMIT_MEMLOCK 0, running only
    /// `refused_mlock_child`. mlock fails there; the Secret still works and says so once. Skipped
    /// as root, whose mlock ignores the limit (CAP_IPC_LOCK).
    #[test]
    fn a_refused_mlock_never_stops_the_buffer() {
        use std::os::unix::process::CommandExt;
        // SAFETY: geteuid(2) cannot fail.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "password::secret::tests::refused_mlock_child", "--ignored", "--nocapture", "--test-threads=1"]);
        cmd.env(REFUSED_CHILD, "1");
        // SAFETY: setrlimit(2) only, async-signal-safe, in the child between fork and exec.
        unsafe {
            cmd.pre_exec(|| {
                let zero = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                if libc::setrlimit(libc::RLIMIT_MEMLOCK, &zero) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
            });
        }
        let out = cmd.output().unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{stdout}\n{stderr}");
        assert!(stdout.contains("1 passed"), "the child test ran: {stdout}");
        assert_eq!(stderr.matches("alpheus-lock: the password buffer is not locked in memory").count(), 1, "{stderr}");
    }

    /// Run only by `a_refused_mlock_never_stops_the_buffer` (ignored otherwise, and a no-op
    /// without its variable).
    #[test]
    #[ignore]
    fn refused_mlock_child() {
        if std::env::var_os(REFUSED_CHILD).is_none() {
            return;
        }
        let mut a = new_secret();
        let b = new_secret();
        assert!(!a.is_locked() && !b.is_locked(), "RLIMIT_MEMLOCK 0 refuses mlock");
        for c in "plover-Xyzzy-42".chars() {
            assert!(a.push(c));
        }
        assert_eq!(a.bytes(), b"plover-Xyzzy-42");
        a.wipe();
        assert!(a.is_empty());
    }
}
