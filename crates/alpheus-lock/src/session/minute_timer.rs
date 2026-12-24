//! The minute timer: a `CLOCK_REALTIME` timerfd armed at the next wall-clock minute boundary.
//!
//! A calloop `Timer` counts on `CLOCK_MONOTONIC`, which stands still while the machine sleeps: after
//! a resume the lock would show the pre-sleep time for up to a minute. A realtime timer expires at
//! once when the wall clock has passed its deadline, and `TFD_TIMER_CANCEL_ON_SET` wakes it when the
//! clock is stepped (NTP, a timezone-less `date -s`). One fd, no thread, one wake-up a minute.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub struct MinuteTimer {
    fd: OwnedFd,
}

/// What reading the timer said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// The minute boundary passed.
    Minute,
    /// The wall clock was stepped (resume, NTP, `date -s`): the time shown may be wrong.
    Stepped,
    /// Nothing to read (a spurious wake-up).
    Nothing,
}

impl MinuteTimer {
    pub fn new() -> io::Result<MinuteTimer> {
        // SAFETY: timerfd_create(2) with valid constants; the returned fd is checked then owned once.
        let fd = unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `fd` is a fresh descriptor nobody else owns.
        Ok(MinuteTimer { fd: unsafe { OwnedFd::from_raw_fd(fd) } })
    }

    pub fn fd(&self) -> &OwnedFd {
        &self.fd
    }

    /// Arms it (replacing any earlier deadline) at the next minute boundary after `now`
    /// (`secs` since the epoch).
    pub fn arm(&self, secs: i64) -> io::Result<()> {
        let (s, n) = crate::layout::minute_deadline(secs);
        // Fallible on a 32-bit `c_long`, infallible here: the fallback is never reached on x86_64.
        #[allow(clippy::unnecessary_fallible_conversions)]
        let nanos = libc::c_long::try_from(n).unwrap_or(libc::c_long::MAX);
        let spec = libc::itimerspec {
            it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: libc::timespec { tv_sec: s as libc::time_t, tv_nsec: nanos },
        };
        // SAFETY: a valid timerfd, a fully initialised itimerspec, no old-value pointer.
        let r = unsafe {
            libc::timerfd_settime(self.fd.as_raw_fd(), libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET, &spec, std::ptr::null_mut())
        };
        if r < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    /// Consumes the expiry (or the cancellation) that made the fd readable.
    pub fn read(&self) -> Tick {
        let mut count = [0u8; 8];
        // SAFETY: reads at most 8 bytes into a live 8-byte buffer from a valid descriptor.
        let r = unsafe { libc::read(self.fd.as_raw_fd(), count.as_mut_ptr().cast(), count.len()) };
        if r == 8 {
            return Tick::Minute;
        }
        match io::Error::last_os_error().raw_os_error() {
            Some(libc::ECANCELED) => Tick::Stepped,
            _ => Tick::Nothing,
        }
    }
}
