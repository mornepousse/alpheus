//! The card programs against dumps: the common hardening, one fixed word if it was refused.
//!
//! Never:
//! - stop a program from starting: a refusal is logged with one fixed word and ignored.
//!
//! See: docs/features/keyring-prompt.md.

use crate::log::log;
use alpheus_common::process::harden::{Hardening, apply};

/// `PR_SET_DUMPABLE` 0 (no core, and /proc and ptrace closed to the user's other processes) and
/// `RLIMIT_CORE` 0; best effort. Called first thing in `main`, before any input is read.
pub fn harden() {
    if apply(Hardening::Full) != (None, None) {
        log("not hardened");
    }
}

#[cfg(test)]
mod tests {
    //! Tests of `harden`, in a forked child: the test process itself stays dumpable.

    use super::*;

    /// Runs `harden` in a child and returns its exit status: 0 when the child is no longer dumpable
    /// and its core limit is (0, 0), else a code saying which failed.
    fn hardened_child(call: bool) -> i32 {
        // SAFETY: the child makes only raw syscalls (prctl, getrlimit, setrlimit) and `_exit`, which are
        // async-signal-safe, so forking a multi-threaded test process is sound; the parent reaps it.
        unsafe {
            let pid = libc::fork();
            assert!(pid >= 0, "fork");
            if pid == 0 {
                if call {
                    harden();
                }
                let dumpable = libc::prctl(libc::PR_GET_DUMPABLE, 0, 0, 0, 0);
                let mut core = libc::rlimit { rlim_cur: 1, rlim_max: 1 };
                libc::getrlimit(libc::RLIMIT_CORE, &mut core);
                let code = if dumpable != 0 {
                    1
                } else if (core.rlim_cur, core.rlim_max) != (0, 0) {
                    2
                } else {
                    0
                };
                libc::_exit(code);
            }
            let mut status = 0;
            assert_eq!(libc::waitpid(pid, &mut status, 0), pid);
            assert!(libc::WIFEXITED(status), "the child exited");
            libc::WEXITSTATUS(status)
        }
    }

    #[test]
    fn harden_makes_the_process_undumpable_without_core() {
        assert_eq!(hardened_child(true), 0);
    }

    #[test]
    fn a_child_that_does_not_harden_is_dumpable() {
        // The check itself bites: without `harden` the child is still dumpable.
        assert_eq!(hardened_child(false), 1);
    }
}
