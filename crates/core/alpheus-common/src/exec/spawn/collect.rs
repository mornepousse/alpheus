//! The wait of `SystemExecutor::run`: a child's two pipes and its pidfd, read in the calling thread.

use std::os::fd::{AsRawFd as _, OwnedFd, RawFd};
use std::process::{ChildStderr, ChildStdout};
use std::time::{Duration, Instant};

use crate::exec::error::ExecError;
use crate::exec::system::{exited, kill_group};

/// What `run` reads from a child: its two pipes, until the child ends or `deadline` passes, in
/// the calling thread. One `poll(2)` waits on the pipes and on the child's pidfd, so output bigger
/// than a pipe's buffer cannot block the child and nothing wakes up at rest. Without a pidfd
/// (kernel before 5.3) the wait on the pipes is cut every 5 ms to ask `exited`. Once the child has
/// ended, what its pipes hold at that moment is read (FIONREAD, once) and no more: a grandchild keeping them open is not
/// waited for. The child is never reaped here (its PID stays ours, see `kill_running`).
pub(in crate::exec) fn collect(
    pid: u32,
    out: &ChildStdout,
    err: &ChildStderr,
    pidfd: Option<&OwnedFd>,
    deadline: Instant,
) -> (Result<(), ExecError>, Vec<u8>, Vec<u8>) {
    let watch = |fd: RawFd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    let mut fds = [watch(out.as_raw_fd()), watch(err.as_raw_fd()), watch(pidfd.map_or(-1, |f| f.as_raw_fd()))];
    let mut bytes = [Vec::new(), Vec::new()];
    let mut chunk = [0u8; 16 * 1024];
    let ended = loop {
        let now = Instant::now();
        if now >= deadline {
            // Child not yet reaped: its PID (= PGID) is ours.
            kill_group(pid);
            break Err(ExecError::Timeout);
        }
        let mut wait = deadline - now;
        if pidfd.is_none() {
            wait = wait.min(Duration::from_millis(5));
        }
        // Rounded up: a remainder under a millisecond must not spin.
        let ms = libc::c_int::try_from(wait.as_millis() + 1).unwrap_or(libc::c_int::MAX);
        #[cfg(test)]
        crate::exec::system::POLLS.with(|p| p.set(p.get() + 1));
        // SAFETY: three valid pollfds (a negative fd is ignored), alive for the call.
        let r = unsafe { libc::poll(fds.as_mut_ptr(), 3, ms) };
        if r < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            let e = std::io::Error::last_os_error().to_string();
            kill_group(pid);
            break Err(ExecError::Io(e));
        }
        for i in 0..2 {
            if fds[i].revents != 0 {
                pull(&mut fds[i], &mut bytes[i], &mut chunk);
            }
        }
        let done = if pidfd.is_some() { Ok(fds[2].revents != 0) } else { exited(pid) };
        match done {
            Ok(true) => break Ok(()),
            Ok(false) => {}
            Err(e) => break Err(e),
        }
    };
    if ended.is_ok() {
        drain_held(&mut fds, &mut bytes, &mut chunk);
    }
    let [o, e] = bytes;
    (ended, o, e)
}

/// The child has ended: what it wrote is in the pipes already. Takes what each pipe holds now, once,
/// and no more: a grandchild still writing (`yes &`) would never let a read-until-empty end, and the
/// deadline is past caring here. The grandchild itself is left alone (it was not asked for, and a
/// command that daemonizes on purpose must survive its launcher); only the wait is cut.
fn drain_held(fds: &mut [libc::pollfd; 3], bytes: &mut [Vec<u8>; 2], chunk: &mut [u8]) {
    for i in 0..2 {
        let mut left = pending(fds[i].fd);
        while left > 0 && fds[i].fd >= 0 {
            let take = left.min(chunk.len());
            let before = bytes[i].len();
            pull(&mut fds[i], &mut bytes[i], &mut chunk[..take]);
            left -= bytes[i].len() - before;
        }
    }
}

/// One read of a pipe `poll` found ready; an end of file or an error takes it out of the poll set.
fn pull(p: &mut libc::pollfd, into: &mut Vec<u8>, chunk: &mut [u8]) {
    // SAFETY: `chunk` is valid for `chunk.len()` bytes; the fd belongs to a live `ChildStd*`.
    let n = unsafe { libc::read(p.fd, chunk.as_mut_ptr().cast(), chunk.len()) };
    match usize::try_from(n) {
        Ok(n) if n > 0 => into.extend_from_slice(&chunk[..n]),
        _ if n < 0 && matches!(std::io::Error::last_os_error().kind(), std::io::ErrorKind::Interrupted) => {}
        _ => p.fd = -1,
    }
}

/// How many bytes `fd` (a pipe) holds right now; 0 for a closed slot or on an error.
fn pending(fd: RawFd) -> usize {
    if fd < 0 {
        return 0;
    }
    let mut n: libc::c_int = 0;
    // SAFETY: FIONREAD writes one c_int through the pointer; `fd` is a live pipe of a `ChildStd*`.
    let r = unsafe { libc::ioctl(fd, libc::FIONREAD, &mut n) };
    if r < 0 { 0 } else { usize::try_from(n).unwrap_or(0) }
}
