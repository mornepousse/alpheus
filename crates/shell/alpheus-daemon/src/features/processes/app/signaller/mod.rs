//! `RealSignaller`, the kill list's signaller: a pidfd pins the process whose start time was read.

mod pidfd;

use alpheus_launcher_kit::processes::sig::Sig;
use alpheus_launcher_kit::processes::signal_error::SignalError;
use alpheus_launcher_kit::processes::signaller::Signaller;
use alpheus_launcher_kit::processes::snapshot::start_time_in;
use pidfd::{PidfdOpen, classify_pidfd_open, pidfd_open, signal_error_of};
use std::cell::RefCell;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::PathBuf;

/// The kill list's `Signaller`: the start time from `stat` under `root`, and the signal through a
/// pidfd.
///
/// `start_time` opens the pidfd first and reads the start time second, and `signal` sends through
/// that descriptor: a pidfd names the process it was opened on for ever, so a pid reused after the
/// check can no longer receive the signal (the start-time check alone leaves that window open).
/// `kill(2)` by pid is the fallback for a kernel without `pidfd_open` (ENOSYS) and for nothing else:
/// any other failure to pin the process sends nothing.
pub struct RealSignaller {
    root: PathBuf,
    /// What `start_time` pinned last; `signal` takes it.
    pinned: RefCell<Pin>,
}

/// What `start_time` left for `signal`.
enum Pin {
    /// Nothing: `signal` without a `start_time` first sends nothing.
    None,
    /// A pidfd opened on this pid before its start time was read.
    Fd(i32, OwnedFd),
    /// A kernel without `pidfd_open`: the pid itself is all there is.
    Fallback(i32),
    /// The pidfd could not be opened for a reason that is not a missing kernel feature: nothing is sent.
    Failed,
}

impl RealSignaller {
    pub fn new(root: PathBuf) -> RealSignaller {
        RealSignaller { root, pinned: RefCell::new(Pin::None) }
    }
}

impl Signaller for RealSignaller {
    fn signal(&self, pid: i32, sig: Sig) -> Result<(), SignalError> {
        let number = match sig {
            Sig::Term => libc::SIGTERM,
            Sig::Kill => libc::SIGKILL,
        };
        let pinned = std::mem::replace(&mut *self.pinned.borrow_mut(), Pin::None);
        let r = match pinned {
            Pin::Fd(pinned_pid, fd) if pinned_pid == pid => {
                // SAFETY: pidfd_send_signal(2) takes the descriptor, a signal number, a null
                // `siginfo` (the default) and no flags; `fd` is open for the whole call.
                let r =
                    unsafe { libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), number, std::ptr::null::<libc::siginfo_t>(), 0) };
                i32::try_from(r).unwrap_or(-1)
            }
            // No pidfd on this kernel: the pid itself, the one case `kill(2)` is used.
            // SAFETY: kill(2) takes two integers and no pointer; `processes::send` has already
            // refused a pid of 1 or below, so this never names init or a process group.
            Pin::Fallback(pinned_pid) if pinned_pid == pid => unsafe { libc::kill(pid, number) },
            // Not pinned, pinned for another pid, or not pinnable: nothing is sent.
            _ => return Err(SignalError::Other),
        };
        if r == 0 { Ok(()) } else { Err(signal_error_of(io::Error::last_os_error().raw_os_error().unwrap_or(0))) }
    }

    fn start_time(&self, pid: i32) -> Option<u64> {
        // Pinned before the start time is read: the process read is the one signalled.
        let pin = match classify_pidfd_open(pidfd_open(pid)) {
            PidfdOpen::Pinned(fd) => Pin::Fd(pid, fd),
            PidfdOpen::Unsupported => Pin::Fallback(pid),
            PidfdOpen::Gone => return None,
            PidfdOpen::Failed => Pin::Failed,
        };
        let start = start_time_in(&self.root, pid)?;
        *self.pinned.borrow_mut() = pin;
        Some(start)
    }
}

#[cfg(test)]
mod tests;
