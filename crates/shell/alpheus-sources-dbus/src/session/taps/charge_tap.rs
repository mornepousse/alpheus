//! `ChargeTap`, the battery row's ask for a full charge or for the limit back.

use crate::session::taps::wake::Wake;
use crate::session::taps::wake::drain;

use std::io::{self, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, PoisonError};

/// What the quick panel's battery row tells the D-Bus thread: the last ask for the one-shot full
/// charge (`true`) or for the limit back (`false`). Each ask is a press, counted and waking the
/// thread even when it repeats the last one, so one that arrives while a call is in flight is
/// still seen (and dropped by the keeper), never lost to a change test. The same socket pair,
/// polled beside the bus: no thread, no timer, nothing at rest.
#[derive(Debug, Default)]
pub struct ChargeTap {
    /// The last ask and the asks so far.
    asked: Mutex<(bool, u64)>,
    wake: Option<(UnixStream, UnixStream)>,
}

impl ChargeTap {
    /// A tap with its socket pair, both ends non-blocking and close-on-exec.
    pub fn new() -> io::Result<ChargeTap> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;
        Ok(ChargeTap { asked: Mutex::new((false, 0)), wake: Some((read, write)) })
    }

    /// The panel asks: kept, counted, the thread woken (a byte already waiting is enough).
    pub fn ask(&self, full: bool) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        *asked = (full, asked.1 + 1);
        drop(asked);
        if let Some((_, w)) = &self.wake {
            let _ = (&*w).write(&[1]);
        }
    }

    /// The asks so far.
    pub fn asks(&self) -> u64 {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).1
    }

    /// The last ask when one came since `seen` (which catches up), else None.
    pub fn asked_since(&self, seen: &mut u64) -> Option<bool> {
        let (full, now) = *self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        (std::mem::replace(seen, now) != now).then_some(full)
    }
}

impl Wake for ChargeTap {
    fn wake_fd(&self) -> Option<RawFd> {
        self.wake.as_ref().map(|(r, _)| r.as_raw_fd())
    }

    fn drain(&self) {
        drain(&self.wake);
    }
}
