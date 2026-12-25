//! The daemon's raw system calls, each wrapped once.
//!
//! They are `poll(2)`, the non-blocking flag of `fcntl(2)`, and `statvfs(2)`.
//!
//! The compositor's sockets, the D-Bus thread and the launcher's hang-up check all wait through
//! `poll`, so the `unsafe` and the retry after a signal live in one place. `set_nonblocking` is
//! what keeps a write to a full pipe or socket from stopping the loop, and `statvfs` is the disk
//! item of the resources module, read on the event loop.
//!
//! Never:
//! - leave a raw call unexplained: every `unsafe` block says why it is sound (CONTRIBUTING.md);
//! - wait for ever: the timeout is the caller's, and a signal that interrupts the wait is retried
//!   rather than reported as an error;
//! - panic: each call answers with `io::Result` or `None`.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/resources.md (the disk item and what it
//! costs on the loop).

use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// A filesystem's size in blocks (the unit cancels out in the percentage).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FsBlocks {
    pub blocks: u64,
    pub free: u64,
    /// Free for an unprivileged user.
    pub avail: u64,
}

/// The real user id of a `/proc/<pid>/status` file: the first number of its `Uid:` line (a pure
/// parse, here because the process list and the lock screen's watch both read it).
pub fn owner(status: &str) -> Option<u32> {
    let line = status.lines().find(|l| l.starts_with("Uid:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// `poll(2)` on `fds`, in milliseconds (`-1`: no timeout, `0`: a look), retried when a signal
/// interrupts it. The number of descriptors with a non-zero `revents`; the events are left in
/// `fds`.
pub fn poll(fds: &mut [libc::pollfd], timeout_ms: i32) -> io::Result<usize> {
    loop {
        // SAFETY: `fds` is a live slice of `pollfd` for the whole call, its length given with it.
        let r = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
        if r >= 0 {
            return Ok(r as usize);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Makes `fd` non-blocking (`fcntl(2)` `F_GETFL` then `F_SETFL | O_NONBLOCK`): a write to a full
/// pipe or socket returns `WouldBlock` instead of stopping the loop.
pub fn set_nonblocking(fd: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: `fd` is a live descriptor borrowed for the whole call; F_GETFL reads its flags only.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: as above; F_SETFL sets the status flags read just before, plus O_NONBLOCK.
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// `statvfs(3)` of `path`; None when the call fails or the path has a NUL byte.
pub fn statvfs(path: &Path) -> Option<FsBlocks> {
    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut st = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `c` is a NUL-terminated string living through the call; `st` is written in full on success.
    if unsafe { libc::statvfs(c.as_ptr(), st.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so the struct is initialised.
    let st = unsafe { st.assume_init() };
    // `fsblkcnt_t` is u32 on some targets and u64 on others: widen without a conversion clippy flags.
    #[allow(clippy::unnecessary_cast, reason = "`fsblkcnt_t` is `u64` on some targets only")]
    let widen = |n: libc::fsblkcnt_t| n as u64;
    Some(FsBlocks { blocks: widen(st.f_blocks), free: widen(st.f_bfree), avail: widen(st.f_bavail) })
}
