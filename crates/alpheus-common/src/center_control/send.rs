//! A request sent to a managed window, never waiting: a nonblocking connect and one write.

use super::show::{Show, encode};
use super::token::{socket_path, token_ok};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Sends `s` to the window of `token`, never waiting: false when nobody listens, the backlog is
/// full or the write is short.
pub fn send(dir: &Path, token: &str, s: &Show) -> bool {
    send_line(dir, token, &encode(s))
}

/// A non-blocking connection to the Unix socket at `path`, or None. It never waits: a listener that
/// has stopped accepting (its queue full) is answered "no" at once, where a blocking `connect` would
/// hold the caller until it came back.
pub fn connect_now(path: &Path) -> Option<OwnedFd> {
    let bytes = path.as_os_str().as_bytes();
    // SAFETY: an all-zero `sockaddr_un` is a valid value (integers and a byte array).
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    // One byte stays zero: the path's end.
    if bytes.is_empty() || bytes.len() >= addr.sun_path.len() {
        return None;
    }
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (d, s) in addr.sun_path.iter_mut().zip(bytes) {
        *d = *s as libc::c_char;
    }
    // SAFETY: socket(2) takes no pointer; the descriptor it returns is wrapped at once.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` is a fresh descriptor nothing else owns.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: connect(2) with a `sockaddr_un` of the size given.
    let r = unsafe { libc::connect(fd.as_raw_fd(), (&raw const addr).cast(), size_of::<libc::sockaddr_un>() as libc::socklen_t) };
    (r == 0).then_some(fd)
}

/// Writes `line` to the socket of `token`, never waiting: a nonblocking connect (a full backlog
/// is `EAGAIN`) and one write. False when nobody listens, the backlog is full or the write is short.
pub(super) fn send_line(dir: &Path, token: &str, line: &str) -> bool {
    if !token_ok(token) {
        return false;
    }
    let Some(fd) = connect_now(&socket_path(dir, token)) else { return false };
    // SAFETY: write(2) of `line`'s bytes on a descriptor `fd` owns.
    let n = unsafe { libc::write(fd.as_raw_fd(), line.as_ptr().cast(), line.len()) };
    usize::try_from(n) == Ok(line.len())
}
