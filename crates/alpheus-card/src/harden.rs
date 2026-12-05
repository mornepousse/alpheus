//! The card programs against dumps: no core file, no ptrace or /proc reading by another process
//! of the same user.
//!
//! Never:
//! - stop a program from starting: a refusal is logged with one fixed word and ignored.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "Common to both".

use crate::log::log;

/// `PR_SET_DUMPABLE` 0 (no core, and /proc and ptrace closed to the user's other processes) and
/// `RLIMIT_CORE` 0; best effort. Called first thing in `main`, before any input is read.
pub fn harden() {
    // SAFETY: prctl(2) with integer arguments only, on the calling process.
    let undumpable = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) } == 0;
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: setrlimit(2) reads the struct it is lent.
    let no_core = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) } == 0;
    if !(undumpable && no_core) {
        log("not hardened");
    }
}

#[cfg(test)]
mod tests;
