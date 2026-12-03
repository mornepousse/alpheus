//! The process's protections, first thing at start, in the parent and in each authentication child
//! (spec § 1): no core dump (`RLIMIT_CORE` 0) and, unless the test binary asks otherwise, not
//! dumpable (`PR_SET_DUMPABLE` 0: no ptrace by the same user, no /proc/<pid>/mem, no smaps).

use crate::Hardening;
use std::io;

/// The two protections as plain syscalls, with no allocation (a unit test runs this in a forked
/// child of the threaded test process): the errno of each failure, (core limit, not dumpable).
/// `KeepDumpable` leaves the second alone and reports no failure for it.
pub fn apply(h: &Hardening) -> (Option<i32>, Option<i32>) {
    let limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: setrlimit(2) with a valid, initialized struct; only this process's limit changes.
    let core = if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &limit) } == 0 { None } else { io::Error::last_os_error().raw_os_error() };
    let dump = match h {
        Hardening::KeepDumpable => None,
        Hardening::Full => {
            let zero: libc::c_ulong = 0;
            // SAFETY: prctl(2) PR_SET_DUMPABLE with integer arguments; only this process changes.
            if unsafe { libc::prctl(libc::PR_SET_DUMPABLE, zero, zero, zero, zero) } == 0 {
                None
            } else {
                io::Error::last_os_error().raw_os_error()
            }
        }
    };
    (core, dump)
}

/// `apply`, with one line per protection that failed (logged by the caller; never fatal: a lock
/// that cannot harden still locks).
pub fn harden(h: &Hardening) -> Vec<String> {
    let (core, dump) = apply(h);
    let mut lines = Vec::new();
    if let Some(e) = core {
        lines.push(format!("core size limit: {}", io::Error::from_raw_os_error(e)));
    }
    if let Some(e) = dump {
        lines.push(format!("not dumpable: {}", io::Error::from_raw_os_error(e)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `h` in a forked child and returns whether the child saw (not dumpable, core limit 0).
    /// Forked: the test process itself must stay dumpable (other tests read /proc/self).
    fn in_child(h: Hardening) -> (bool, bool) {
        // SAFETY: fork(2); the child makes only syscalls (`apply`, prctl, getrlimit) and leaves
        // through _exit, never returning into the test harness.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let _ = apply(&h);
            let zero: libc::c_ulong = 0;
            // SAFETY: prctl(2) PR_GET_DUMPABLE reads a flag of this process.
            let dumpable = unsafe { libc::prctl(libc::PR_GET_DUMPABLE, zero, zero, zero, zero) };
            let mut r = libc::rlimit { rlim_cur: 1, rlim_max: 1 };
            // SAFETY: getrlimit(2) into a valid struct.
            unsafe { libc::getrlimit(libc::RLIMIT_CORE, &mut r) };
            let code = i32::from(dumpable == 0) * 2 + i32::from(r.rlim_cur == 0 && r.rlim_max == 0);
            // SAFETY: _exit(2) ends the child without unwinding into the harness.
            unsafe { libc::_exit(code) };
        }
        let mut status = 0;
        // SAFETY: waitpid(2) on the child just forked.
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        assert!(libc::WIFEXITED(status), "the child did not exit");
        let code = libc::WEXITSTATUS(status);
        (code & 2 != 0, code & 1 != 0)
    }

    #[test]
    fn full_hardening_leaves_no_core_and_nothing_to_ptrace() {
        assert_eq!(in_child(Hardening::Full), (true, true));
    }

    #[test]
    fn the_test_binary_may_stay_dumpable_but_never_dumps_core() {
        assert_eq!(in_child(Hardening::KeepDumpable), (false, true));
    }
}
