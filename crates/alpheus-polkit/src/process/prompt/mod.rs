//! The prompt child: started, watched, stopped and reaped.
//!
//! It is started with the request on its stdin, watched through a pidfd, stopped by SIGTERM and
//! reaped for its exit status.
//!
//! Never:
//! - put anything of the request on the command line: it is visible in `/proc`;
//! - signal any pid but the one this struct started;
//! - log what the request or the child's status carries.
//!
//! See: docs/features/polkit.md.

pub mod outcome;

use alpheus_common::exec::unblock_signals;
use alpheus_common::polkit_request::{self, request::Request};
use libc::c_int;
use outcome::PromptOutcome;
use std::io::{self, Write};
use std::os::fd::{AsFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

pub struct Prompt {
    /// The child this struct started; 0 once it is reaped.
    pid: i32,
    pidfd: OwnedFd,
}

impl Prompt {
    /// Starts `path` with no argument: the request written to its stdin, which is then closed;
    /// stdout to null, stderr inherited.
    pub fn start(path: &Path, request: &Request) -> io::Result<Prompt> {
        let mut command = Command::new(path);
        command.stdin(Stdio::piped()).stdout(Stdio::null());
        // The resident blocks SIGTERM and SIGINT for its signalfd, and a child inherits the mask:
        // the prompt is born with every signal unblocked, so that `stop` reaches it.
        // SAFETY: `unblock_signals` only makes async-signal-safe calls.
        unsafe {
            command.pre_exec(unblock_signals);
        }
        // A resident that crashes runs no drop: the card gets SIGTERM rather than keep the
        // keyboard as an orphan. The signal follows the forking thread, the resident's only one.
        let resident = std::process::id() as libc::pid_t;
        // SAFETY: the closure only makes async-signal-safe calls and builds its error without
        // allocating.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // The resident may have gone between the fork and the prctl.
                if libc::getppid() != resident {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let pid = i32::try_from(child.id()).map_err(io::Error::other)?;
        // A request is a few kilobytes, but a pipe can be shrunk below that (pipe-user-pages-soft).
        // The prompt reads its stdin first, so the write completes either way; a child that
        // already left only makes it fail, and its exit status says so.
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&polkit_request::request::encode(request));
        }
        // `Child` is dropped without waiting; `reap` (or this struct's drop) waits on the pid.
        match pidfd_open(pid) {
            Ok(pidfd) => Ok(Prompt { pid, pidfd }),
            Err(e) => {
                end(pid);
                Err(e)
            }
        }
    }

    /// Readable once the child has ended.
    pub fn pidfd(&self) -> BorrowedFd<'_> {
        self.pidfd.as_fd()
    }

    /// SIGTERM to the child; only this one.
    pub fn stop(&self) {
        if self.pid > 0 {
            // SAFETY: plain syscall on the pid this struct started and has not reaped.
            unsafe { libc::kill(self.pid, libc::SIGTERM) };
        }
    }

    /// Waits for the child (it has ended, or is ending) and reads its status.
    pub fn reap(mut self) -> PromptOutcome {
        let pid = std::mem::take(&mut self.pid);
        PromptOutcome::of(wait(pid).unwrap_or_else(|| ExitStatus::from_raw(libc::SIGKILL)))
    }
}

impl Drop for Prompt {
    /// A resident that leaves with a prompt still running ends it rather than orphan it.
    fn drop(&mut self) {
        if self.pid > 0 {
            end(self.pid);
        }
    }
}

fn pidfd_open(pid: i32) -> io::Result<OwnedFd> {
    // SAFETY: pidfd_open takes a pid and flags and returns a new fd or -1.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh descriptor nobody else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(fd as c_int) })
}

fn wait(pid: i32) -> Option<ExitStatus> {
    let mut status: c_int = 0;
    loop {
        // SAFETY: `status` is a valid out pointer; `pid` is our own child.
        let r = unsafe { libc::waitpid(pid, &mut status, 0) };
        if r == pid {
            return Some(ExitStatus::from_raw(status));
        }
        if r < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return None;
        }
    }
}

/// Kills our own child and collects it.
fn end(pid: i32) {
    // SAFETY: plain syscall on a pid this module started and has not reaped.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    let _ = wait(pid);
}

#[cfg(test)]
mod tests;
