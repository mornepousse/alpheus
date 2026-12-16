//! The handle of a watched program (`spawn_watched`): its pidfd, its reaped end, its standard input
//! and output as the caller asked. A move out of `system.rs`, kept verbatim: that file stays under its ceiling.

use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use super::capture::readable;
use super::system::signal_group_and_pid;
use super::{ExecError, MAX_INPUT, Watched, WatchedInput};

/// The standard output of a watched program: the file (created owner-only when missing, emptied
/// first, never through a link), else nowhere.
pub(super) fn watched_stdout(stdout: Option<&std::path::Path>) -> Result<Stdio, ExecError> {
    let Some(path) = stdout else { return Ok(Stdio::null()) };
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        // Never through a link: one planted where the output goes is refused.
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| ExecError::Io(e.to_string()))?;
    Ok(Stdio::from(file))
}

/// The standard input of a watched program, and the bytes to write to its pipe once it runs:
/// refused (nothing started) past one page, or for a file that cannot be opened read-only, never
/// through a link. The caller makes the file 0600 in a private directory (a text that must not be
/// readable by others): this opens, it does not check.
pub(super) fn watched_stdin(input: Option<WatchedInput<'_>>) -> Result<(Stdio, Option<&[u8]>), ExecError> {
    match input {
        None => Ok((Stdio::null(), None)),
        Some(WatchedInput::Bytes(bytes)) if bytes.len() > MAX_INPUT => {
            Err(ExecError::Io(format!("standard input of {} bytes refused (at most {MAX_INPUT})", bytes.len())))
        }
        Some(WatchedInput::Bytes(bytes)) => Ok((Stdio::piped(), Some(bytes))),
        Some(WatchedInput::File(path)) => {
            use std::os::unix::fs::OpenOptionsExt;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)
                .map_err(|e| ExecError::Io(e.to_string()))?;
            Ok((Stdio::from(file), None))
        }
    }
}

/// A pidfd for our child `pid` (Linux 5.3 or later), None when the kernel cannot give one.
pub(super) fn pidfd_open(pid: u32) -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::FromRawFd;
    let pid = libc::pid_t::try_from(pid).ok()?;
    // SAFETY: pidfd_open(2) takes a pid and flags, no pointer; a result of 0 or more is a new
    // descriptor that nobody else owns, so `OwnedFd` may take it.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    let fd = libc::c_int::try_from(fd).ok().filter(|fd| *fd >= 0)?;
    // SAFETY: `fd` was just returned by the kernel to us alone (see above).
    Some(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })
}

/// `spawn_watched`'s program: the child, its pidfd, and its end once reaped.
pub(super) struct WatchedChild {
    pub(super) child: Child,
    pub(super) pidfd: std::os::fd::OwnedFd,
    pub(super) ended: Option<Option<i32>>,
    /// Let run on (`release`): the drop leaves it alone.
    pub(super) released: bool,
}

impl Watched for WatchedChild {
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd> {
        self.pidfd.try_clone().ok()
    }

    fn try_exit(&mut self) -> Option<Option<i32>> {
        if self.ended.is_none() {
            // An error of waitpid on our own child cannot leave it running: it is counted as gone.
            match self.child.try_wait() {
                Ok(Some(status)) => self.ended = Some(status.code()),
                Ok(None) => {}
                Err(_) => self.ended = Some(None),
            }
        }
        self.ended
    }

    fn interrupt(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        let sent = signal_group_and_pid(self.child.id(), libc::SIGINT);
        // A stopped group keeps the signal pending: wake it, as a shell does for a stopped job.
        signal_group_and_pid(self.child.id(), libc::SIGCONT);
        sent
    }

    fn terminate(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        let sent = signal_group_and_pid(self.child.id(), libc::SIGTERM);
        // A stopped group keeps the signal pending: wake it, as a shell does for a stopped job.
        signal_group_and_pid(self.child.id(), libc::SIGCONT);
        sent
    }

    fn pause(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        signal_group_and_pid(self.child.id(), libc::SIGSTOP)
    }

    fn resume(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        signal_group_and_pid(self.child.id(), libc::SIGCONT)
    }

    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>> {
        use std::os::fd::AsRawFd;
        let start = Instant::now();
        while self.try_exit().is_none() {
            let Some(left) = limit.checked_sub(start.elapsed()).filter(|d| !d.is_zero()) else { break };
            let ms = i32::try_from(left.as_millis()).unwrap_or(i32::MAX).max(1);
            // Readable means ended; quiet means the limit passed; an error is read as an end below.
            if readable(self.pidfd.as_raw_fd(), ms).is_err() {
                break;
            }
        }
        self.try_exit()
    }

    fn pid(&self) -> Option<u32> {
        self.ended.is_none().then(|| self.child.id())
    }

    fn release(mut self: Box<Self>) {
        self.released = true;
    }
}

impl Drop for WatchedChild {
    fn drop(&mut self) {
        if !self.released && self.try_exit().is_none() {
            // Not reaped: the group is still the program's own, and its pid too if it left the group,
            // so the wait below never waits for a program the kill missed.
            signal_group_and_pid(self.child.id(), libc::SIGKILL);
            let _ = self.child.wait();
        }
    }
}
