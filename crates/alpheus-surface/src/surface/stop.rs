//! A stop signal (SIGTERM, SIGHUP, SIGINT) as a source of the loop. The loop sleeps with no timer
//! while the box is hidden behind a tool's terminal, and calloop resumes its wait after a signal's
//! handler, so a handler flag alone would be seen at the next wake-up, maybe never. The signals are
//! blocked in every thread (before any exists) and read from a signalfd on the loop, which raises
//! the same `STOP_REQUESTED` the terminal's handler does.
//!
//! Never:
//! - leave a signal unblocked in a thread: the stop would have two paths;
//! - read anything else from the descriptor than the signal's number.
//!
//! See: docs/cli.md ("Signals").

use alpheus_common::shutdown::{SIGNAL_RECEIVED, STOP_REQUESTED, block_signals};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, Mode, PostAction};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::Ordering;

/// The stop signals blocked in this thread (and the ones made after it): unblocked again when this
/// drops, on every way out of the surface, so a fallback to the terminal version in the same
/// process gets its own handlers' signals, and the programs it starts a clean mask.
pub struct Blocked(libc::sigset_t);

impl Drop for Blocked {
    fn drop(&mut self) {
        // SAFETY: pthread_sigmask on the calling thread with a valid set; nothing is kept.
        unsafe { libc::pthread_sigmask(libc::SIG_UNBLOCK, &self.0, std::ptr::null_mut()) };
    }
}

/// Blocks the stop signals in this thread and every one made after it. Call before any thread
/// exists; `install` then wakes the loop with them.
pub fn block() -> io::Result<Blocked> {
    block_signals().map(Blocked)
}

/// The loop wakes, and the stop flag rises, when one of the blocked signals of `set` arrives.
pub fn install<D>(event_loop: &EventLoop<'static, D>, blocked: &Blocked) -> io::Result<()> {
    let set = &blocked.0;
    // SAFETY: signalfd(2) with a valid set; a result of 0 or more is a new descriptor of ours.
    let raw = unsafe { libc::signalfd(-1, set, libc::SFD_NONBLOCK | libc::SFD_CLOEXEC) };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` was just returned by the kernel to us alone.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    event_loop
        .handle()
        .insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, fd, _| {
            if let Some(sig) = read_signal(fd.as_raw_fd()) {
                SIGNAL_RECEIVED.store(sig, Ordering::SeqCst);
                STOP_REQUESTED.store(true, Ordering::SeqCst);
            }
            Ok(PostAction::Continue)
        })
        .map_err(|_| io::Error::other("no signal source"))?;
    Ok(())
}

/// The number of the signal waiting on `fd`, if one is.
fn read_signal(fd: i32) -> Option<i32> {
    let mut info = std::mem::MaybeUninit::<libc::signalfd_siginfo>::zeroed();
    let size = size_of::<libc::signalfd_siginfo>();
    // SAFETY: read(2) into a buffer of exactly one `signalfd_siginfo`.
    let n = unsafe { libc::read(fd, info.as_mut_ptr().cast(), size) };
    // SAFETY: zero-initialised, and fully written when `n == size`.
    (n == size as isize).then(|| unsafe { info.assume_init() }.ssi_signo as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocked_here(sig: libc::c_int) -> bool {
        // SAFETY: reads the calling thread's mask into a zeroed set.
        unsafe {
            let mut cur: libc::sigset_t = std::mem::zeroed();
            libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut cur);
            libc::sigismember(&cur, sig) == 1
        }
    }

    /// The mask is per thread: a thread of its own, so the test binary's others are untouched.
    #[test]
    fn the_stop_signals_are_unblocked_when_the_surface_lets_go() {
        std::thread::spawn(|| {
            let guard = block().unwrap();
            for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                assert!(blocked_here(sig), "blocked while the surface runs");
            }
            drop(guard);
            for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                assert!(!blocked_here(sig), "unblocked once it is over (a fallback installs handlers)");
            }
        })
        .join()
        .unwrap();
    }
}
