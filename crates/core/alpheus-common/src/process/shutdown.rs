//! Clean shutdown on signal, shared by the TUI and the daemon.
//! The stop signals are BLOCKED in every thread and awaited by a guard thread
//! (`block`, `wait_signal`): no periodic wake-up while the program runs. The
//! TUI's guard then raises `STOP_REQUESTED`, which its loop sees on the next
//! turn; the daemon's tells its loop. A program that spawns a command while
//! they are blocked unblocks them in the child (a mask survives `exec`).
//!
//! In both cases, `watch` forces the exit if the loop does not finish on
//! its own within the grace period.
//!
//! Never:
//! - handle a signal in a thread of the daemon: they are blocked everywhere and read on the loop,
//!   so a stop is one path (docs/cli.md, "Signals");
//! - leave the terminal in raw mode or a trial unrestored: the TUI's loop and the daemon's
//!   `shut_down` each end their own way (`the_displays_are_restored_before_the_app_is_dropped`,
//!   `shutting_down_closes_and_saves_the_pad`).
//!
//! See: docs/cli.md (the exit codes and the grace period), docs/ARCHITECTURE.md ("Entry points").

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Raised by SIGTERM or SIGHUP (TUI): the loop exits normally.
pub static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// The daemon's terminating signals: SIGTERM (pkill, end of session),
/// SIGHUP, SIGINT.
pub const STOP_SIGNALS: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT];

/// Blocks the daemon's terminating signals: see `block`.
pub fn block_signals() -> io::Result<libc::sigset_t> {
    block(&STOP_SIGNALS)
}

/// Blocks `signals` in the calling thread and in every thread spawned
/// AFTERWARDS (they inherit the mask): call before any thread exists.
pub fn block(signals: &[libc::c_int]) -> io::Result<libc::sigset_t> {
    // SAFETY: sigset_t is a plain C struct, initialised by sigemptyset
    // before use; pthread_sigmask keeps no pointer.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for &s in signals {
            libc::sigaddset(&mut set, s);
        }
        let r = libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        if r != 0 {
            return Err(io::Error::from_raw_os_error(r));
        }
        Ok(set)
    }
}

/// Waits, without spinning, for one of the blocked signals; returns its number.
pub fn wait_signal(set: &libc::sigset_t) -> libc::c_int {
    let mut sig: libc::c_int = 0;
    loop {
        // SAFETY: `set` and `sig` live for the duration of the call.
        if unsafe { libc::sigwait(set, &mut sig) } == 0 {
            return sig;
        }
    }
}

/// Watchdog thread: waits for the stop flag, gives the loop `grace` to exit
/// on its own (and raise `done`), otherwise calls `force`. Returns `true` if
/// the exit was forced. Depends on neither the terminal nor crossterm:
/// testable with local flags and short delays.
pub fn watch(stop: &AtomicBool, done: &AtomicBool, grace: Duration, step: Duration, force: impl FnOnce()) -> bool {
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(step);
    }
    let t = Instant::now();
    while t.elapsed() < grace {
        if done.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(step);
    }
    if done.load(Ordering::SeqCst) {
        return false;
    }
    force();
    true
}
