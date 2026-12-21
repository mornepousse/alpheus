//! The process's protections against dumps, as plain syscalls: no core file (`RLIMIT_CORE` 0) and,
//! unless a test binary asks otherwise, not dumpable (`PR_SET_DUMPABLE` 0: no ptrace by the same
//! user, no `/proc/<pid>/mem`, no smaps).
//!
//! Never: allocate (a unit test runs `apply` in a forked child of a threaded process).
//! See: docs/features/lock.md, docs/features/polkit.md

use std::io;

/// What `apply` does. The production programs always pass `Full`; only the lock's test binary may
/// keep the process dumpable, so the memory tests can read its PSS.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hardening {
    Full,
    KeepDumpable,
}

/// The two protections, with no allocation: the errno of each failure, (core limit, not dumpable).
/// `KeepDumpable` leaves the second alone and reports no failure for it.
pub fn apply(h: Hardening) -> (Option<i32>, Option<i32>) {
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

#[cfg(test)]
mod tests;
