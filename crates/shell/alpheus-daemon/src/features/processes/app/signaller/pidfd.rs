//! What `pidfd_open(2)` answered, and the word an errno becomes in the box.

use alpheus_launcher_kit::processes::signal_error::SignalError;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};

/// What opening a pidfd came to.
pub(super) enum PidfdOpen<T> {
    Pinned(T),
    /// ENOSYS: this kernel has no `pidfd_open`.
    Unsupported,
    /// ESRCH: the process is gone.
    Gone,
    /// Any other error: the process cannot be pinned, so it is not signalled.
    Failed,
}

/// What `kill(2)` or `pidfd_send_signal(2)` failing with `errno` means for the list.
pub fn signal_error_of(errno: i32) -> SignalError {
    match errno {
        libc::ESRCH => SignalError::Gone,
        libc::EPERM => SignalError::Denied,
        _ => SignalError::Other,
    }
}

/// `pidfd_open`'s result, or its errno, as one of the four outcomes: only ENOSYS allows `kill(2)`.
pub(super) fn classify_pidfd_open<T>(result: Result<T, i32>) -> PidfdOpen<T> {
    match result {
        Ok(fd) => PidfdOpen::Pinned(fd),
        Err(libc::ENOSYS) => PidfdOpen::Unsupported,
        Err(libc::ESRCH) => PidfdOpen::Gone,
        Err(_) => PidfdOpen::Failed,
    }
}

/// A pidfd for `pid`, or the errno `pidfd_open(2)` failed with.
pub(super) fn pidfd_open(pid: i32) -> Result<OwnedFd, i32> {
    // SAFETY: pidfd_open(2) takes two integers and no pointer; a result of 0 or more is a new
    // descriptor that nothing else owns, wrapped at once.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error().raw_os_error().unwrap_or(0));
    }
    // SAFETY: `fd` is the descriptor just returned and owned by nothing else.
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}
