//! `UnitsTap`, the loop's word to read the failed-units count again.

use crate::session::taps::wake::Wake;
use crate::session::taps::wake::drain;

use std::io::{self, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering};

/// What the loop asks the D-Bus thread about the failed-units count: one
/// word, "read it again now" (`failed-refresh`). Unlike a panel tap it has no scope: each poke is
/// counted, so one that arrives while the thread is busy is still read once, and a count read
/// twice for one poke never happens. The same socket pair, polled beside the bus: no thread, no
/// timer, nothing at rest.
#[derive(Debug, Default)]
pub struct UnitsTap {
    pokes: AtomicU64,
    wake: Option<(UnixStream, UnixStream)>,
}

impl UnitsTap {
    /// A tap with its socket pair, both ends non-blocking and close-on-exec.
    pub fn new() -> io::Result<UnitsTap> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;
        Ok(UnitsTap { pokes: AtomicU64::new(0), wake: Some((read, write)) })
    }

    /// Asks for a read now: counted, and the thread woken (a byte already waiting is enough).
    pub fn poke(&self) {
        self.pokes.fetch_add(1, Ordering::SeqCst);
        if let Some((_, w)) = &self.wake {
            let _ = (&*w).write(&[1]);
        }
    }

    /// The pokes so far.
    pub fn pokes(&self) -> u64 {
        self.pokes.load(Ordering::SeqCst)
    }

    /// Whether a poke came since `seen`, which then catches up with it.
    pub fn poked_since(&self, seen: &mut u64) -> bool {
        let now = self.pokes();
        std::mem::replace(seen, now) != now
    }
}

impl Wake for UnitsTap {
    fn wake_fd(&self) -> Option<RawFd> {
        self.wake.as_ref().map(|(r, _)| r.as_raw_fd())
    }

    fn drain(&self) {
        drain(&self.wake);
    }
}
