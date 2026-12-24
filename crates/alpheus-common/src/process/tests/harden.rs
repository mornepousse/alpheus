//! Tests of `apply`, each in a forked child: the test process itself must stay dumpable.

use crate::process::harden::*;

/// Runs `h` (or nothing) in a forked child and returns whether the child saw (not dumpable, core
/// limit 0). Forked: other tests read /proc/self, which a hardened test process would close.
fn in_child(h: Option<Hardening>) -> (bool, bool) {
    // SAFETY: fork(2); the child makes only syscalls (`apply`, prctl, getrlimit) and leaves
    // through _exit, never returning into the test harness.
    let pid = unsafe { libc::fork() };
    assert!(pid >= 0, "fork failed");
    if pid == 0 {
        if let Some(h) = h {
            let _ = apply(h);
        }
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
    assert_eq!(in_child(Some(Hardening::Full)), (true, true));
}

#[test]
fn the_test_binary_may_stay_dumpable_but_never_dumps_core() {
    assert_eq!(in_child(Some(Hardening::KeepDumpable)), (false, true));
}

#[test]
fn a_child_that_does_not_apply_is_dumpable_with_a_core() {
    // The check itself bites: without `apply` the child is still dumpable (its core limit is the
    // test runner's, which may or may not be 0).
    assert!(!in_child(None).0);
}
