//! `Wake`, what the D-Bus thread polls beside the bus's socket, and the draining of a tap's socket.

use std::io::Read;
use std::os::fd::RawFd;
use std::os::unix::net::UnixStream;

/// What the D-Bus thread polls beside the bus's socket: the end it waits on, and the word to
/// drain once it is read.
pub trait Wake: Send + Sync {
    fn wake_fd(&self) -> Option<RawFd>;
    fn drain(&self);
}

pub(super) fn drain(wake: &Option<(UnixStream, UnixStream)>) {
    if let Some((r, _)) = wake {
        let mut buf = [0u8; 64];
        while matches!((&*r).read(&mut buf), Ok(n) if n > 0) {}
    }
}
