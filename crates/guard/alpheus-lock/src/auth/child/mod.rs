//! `Link`, the parent's end of one authentication child; the fork that makes one, the child's loop.

pub mod children;

use crate::Hardening;
use crate::auth::authenticator::Authenticator;
use crate::auth::reap::Reap;
use crate::auth::wire;
use crate::log;
use crate::password::secret::new_secret;
use crate::process::harden;
use std::io::{self, Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd};
use std::os::unix::net::UnixStream;

/// The child's socket, once its other descriptors are gone.
const SOCKET_FD: libc::c_int = 3;

/// The parent's end of one child.
pub struct Link {
    stream: UnixStream,
    pid: libc::pid_t,
    /// `end` reaped it: its pid is no longer ours to wait for.
    reaped: bool,
}

impl Link {
    pub fn send(&self, password: &[u8]) -> io::Result<()> {
        wire::send(&mut &self.stream, password)
    }

    /// A second descriptor on the same socket, for the event loop's watch.
    pub fn reader(&self) -> io::Result<UnixStream> {
        self.stream.try_clone()
    }

    pub fn pid(&self) -> libc::pid_t {
        self.pid
    }
}

/// The child's loop: one attempt in, read straight into a locked Secret (no other copy), checked,
/// the buffer wiped, one reply out. Returns at the parent's end (EOF) or on a malformed attempt:
/// the parent then reads EOF and says "unavailable".
pub fn serve<S: Read + Write, A: Authenticator>(stream: &mut S, auth: &mut A) {
    let mut secret = new_secret();
    loop {
        let mut h = [0u8; 2];
        if stream.read_exact(&mut h).is_err() {
            return;
        }
        if secret.read_from(stream, usize::from(u16::from_le_bytes(h))).is_err() {
            return;
        }
        let verdict = auth.check(secret.bytes());
        secret.wipe();
        if wire::reply(stream, &verdict).is_err() {
            return;
        }
    }
}

fn reap_now(pid: libc::pid_t) -> bool {
    let mut status = 0;
    // SAFETY: waitpid(2) on our own child, WNOHANG: never blocks.
    let r = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
    r == pid || (r == -1 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted)
}

impl Link {
    /// Closes our end, SIGKILL, then one non-blocking reap (the event loop never waits on a child:
    /// one stuck in uninterruptible sleep would freeze the locker). The pid still owed a reap, if any.
    fn end(mut self, reap: Reap) -> Option<libc::pid_t> {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        // SAFETY: kill(2) on our own child, not yet reaped, so its pid cannot have been reused.
        unsafe { libc::kill(self.pid, libc::SIGKILL) };
        self.reaped = true; // Drop leaves it to the caller
        (!reap(self.pid)).then_some(self.pid)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // EOF for the child even while the event loop still holds a duplicate of the socket.
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        if !self.reaped {
            let mut status = 0;
            // SAFETY: waitpid(2) on our own child, without blocking: reaps it if it already ended.
            unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
        }
    }
}

/// Forks one child that runs `serve` with what `make` builds in it (None: it exits at once, and the
/// parent reads EOF). Only while the process is single-threaded (start-up; see the module doc).
pub fn fork_child<A: Authenticator, F: Fn() -> Option<A>>(make: &F, hardening: &Hardening) -> io::Result<Link> {
    let (parent_end, child_end) = UnixStream::pair()?;
    // SAFETY: getpid(2) cannot fail.
    let parent = unsafe { libc::getpid() };
    // SAFETY: fork(2) while the process is single-threaded: the child may run any code. It never
    // returns from this function (`_exit` below).
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => {
            // Numbers only: `only_the_socket` closes them (an OwnedFd closed twice would abort).
            let _ = parent_end.into_raw_fd();
            let code = child_main(child_end.into_raw_fd(), parent, make, hardening);
            // SAFETY: _exit(2) ends the child without running the parent's exit handlers or
            // destructors (the parent's lock file, its other links are not this process's to drop).
            unsafe { libc::_exit(code) }
        }
        pid => {
            drop(child_end);
            Ok(Link { stream: parent_end, pid, reaped: false })
        }
    }
}

fn child_main<A: Authenticator, F: Fn() -> Option<A>>(socket: libc::c_int, parent: libc::pid_t, make: &F, hardening: &Hardening) -> i32 {
    // First: nothing of the parent's survives here (the lock file, the other child's socket);
    // stdio stays, /dev/null on any slot the socket left.
    if !only_the_socket(socket) || !stdio_open() {
        return 1;
    }
    let signal = libc::SIGKILL as libc::c_ulong;
    let zero: libc::c_ulong = 0;
    // SAFETY: prctl(2) PR_SET_PDEATHSIG with integer arguments: dies with the parent (the thread
    // that forked it, the parent's main thread, which lives as long as the parent) even when a PAM
    // module never returns to read the EOF.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, signal, zero, zero, zero) };
    // SAFETY: getppid(2) cannot fail.
    if unsafe { libc::getppid() } != parent {
        return 0; // the parent died before the line above
    }
    for line in harden::harden(*hardening) {
        log::write(&format!("authentication child: hardening: {line}"));
    }
    // SAFETY: SOCKET_FD is the socket `only_the_socket` placed there, owned by nothing else here.
    let mut stream = unsafe { UnixStream::from_raw_fd(SOCKET_FD) };
    let Some(mut auth) = make() else { return 1 };
    serve(&mut stream, &mut auth);
    0
}

/// Moves `socket` to SOCKET_FD (dup2 closes whatever was there) and closes every descriptor above
/// it: what stays is stdio and the socket. False if the socket could not be placed.
fn only_the_socket(socket: libc::c_int) -> bool {
    if socket != SOCKET_FD {
        // SAFETY: dup2(2) and close(2) on descriptors this process owns.
        unsafe {
            if libc::dup2(socket, SOCKET_FD) != SOCKET_FD {
                return false;
            }
            libc::close(socket);
        }
    }
    close_from(SOCKET_FD + 1);
    true
}

/// Closes every descriptor from `first` up: close_range(2), else one by one up to the limit.
fn close_from(first: libc::c_int) {
    let (from, to, flags) = (first as libc::c_uint, libc::c_uint::MAX, 0 as libc::c_uint);
    // SAFETY: close_range(2) closes descriptors of this process only.
    if unsafe { libc::syscall(libc::SYS_close_range, from, to, flags) } != 0 {
        // SAFETY: sysconf(3) reads a limit.
        let max = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) };
        let last = if max > 0 { libc::c_int::try_from(max).unwrap_or(libc::c_int::MAX) } else { 1024 };
        for fd in first..last {
            // SAFETY: close(2) on a number that may or may not be open: EBADF is harmless.
            unsafe { libc::close(fd) };
        }
    }
}

/// Opens /dev/null on any closed stdio slot (0–2), so that nothing else (the lock file, a socket)
/// ever lands there: in the parent first thing, in each child once its socket is placed. False
/// if a slot could not be filled.
pub fn stdio_open() -> bool {
    for fd in 0..3 {
        // SAFETY: fcntl(2) F_GETFD only reads whether `fd` is open.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } != -1 {
            continue;
        }
        // SAFETY: open(2) of a NUL-terminated path; the lowest free number is `fd` or below it,
        // and every slot below is open (checked in order), so it is `fd`.
        let n = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_RDWR) };
        if n != fd {
            if n >= 0 {
                // SAFETY: close(2) of the descriptor just opened.
                unsafe { libc::close(n) };
            }
            return false;
        }
    }
    true
}
