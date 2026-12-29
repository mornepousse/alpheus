//! What the loop asks the D-Bus thread for the quick panel's Wi-Fi and Bluetooth readings.
//!
//! It is the
//! scope the open panel shows, and a socket pair whose first end the thread polls beside the bus's
//! own socket; the loop writes one byte to the second when the scope changes, never otherwise (no
//! wake-up at rest). Without the pair (`default()`, the tests' tap) the scope is still kept, and
//! nothing wakes: a session reads it when it starts and on each `Signal::poke`. The tap also counts
//! the panel's opens (Closed to any other scope): a close and a reopen the thread reads as one poke
//! are still a new open, and a state read for an earlier open is told apart from the current one's.
//!
//! Never:
//! - wake the thread when nothing changed: the byte is written on a scope change only, and the
//!   panel's own tests measure that nothing wakes at rest
//!   (`at_rest_no_wakeups_after_the_wifi_detail`, `at_rest_no_wakeups_after_the_vpn_detail`);
//! - outlive the panel: the scope goes back to `Closed` whatever closes it
//!   (`the_vpn_tap_follows_the_panel`, `the_quick_panel_lets_go_of_the_sound_and_its_timer_whatever_closes_it`).
//!
//! See: docs/features/quick-settings.md ("The reads on the D-Bus thread"), docs/decisions.md ("The
//! quick panel reads the sink list through a shared tap").

use crate::session::taps::wake::Wake;
use crate::session::taps::wake::drain;

use alpheus_sources::panel_scope::PanelScope;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Default)]
pub struct Tap {
    /// The scope asked (the default: closed), and the opens so far.
    scope: Mutex<(PanelScope, u64)>,
    wake: Option<(UnixStream, UnixStream)>,
}

impl Tap {
    /// A tap with its socket pair, both ends non-blocking and close-on-exec.
    pub fn new() -> io::Result<Tap> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;
        Ok(Tap { scope: Mutex::new((PanelScope::Closed, 0)), wake: Some((read, write)) })
    }

    pub fn scope(&self) -> PanelScope {
        self.snapshot().0
    }

    /// The scope asked and the opens so far, read together.
    pub fn snapshot(&self) -> (PanelScope, u64) {
        *self.scope.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The loop asks for `scope`: kept, and the thread woken when it changed (a byte already waiting
    /// is enough: a full socket is not an error); from closed to another scope, one more open. True
    /// when it changed.
    pub fn set(&self, scope: PanelScope) -> bool {
        let changed = {
            let mut s = self.scope.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = s.0 != scope;
            if s.0 == PanelScope::Closed && scope != PanelScope::Closed {
                s.1 = s.1.wrapping_add(1);
            }
            s.0 = scope;
            changed
        };
        if changed && let Some((_, w)) = &self.wake {
            let _ = (&*w).write(&[1]);
        }
        changed
    }

    /// The end the D-Bus thread polls; None for the tests' tap.
    pub fn wake_fd(&self) -> Option<RawFd> {
        self.wake.as_ref().map(|(r, _)| r.as_raw_fd())
    }

    /// Reads every byte waiting, so the poll sleeps again.
    pub fn drain(&self) {
        drain(&self.wake);
    }
}

impl Wake for Tap {
    fn wake_fd(&self) -> Option<RawFd> {
        Tap::wake_fd(self)
    }

    fn drain(&self) {
        Tap::drain(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::taps::charge_tap::ChargeTap;

    fn readable(fd: RawFd) -> bool {
        let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd, a zero timeout.
        unsafe { libc::poll(&mut p, 1, 0) > 0 }
    }

    #[test]
    fn the_charge_tap_keeps_the_last_ask_once_per_press() {
        let tap = ChargeTap::new().unwrap();
        let mut seen = 0;
        assert_eq!(tap.asked_since(&mut seen), None);
        tap.ask(true);
        assert_eq!((tap.asked_since(&mut seen), seen), (Some(true), 1));
        assert_eq!(tap.asked_since(&mut seen), None);
        tap.ask(true);
        tap.ask(false);
        assert_eq!(tap.asked_since(&mut seen), Some(false), "the last of two asks, once");
        assert_eq!((tap.asked_since(&mut seen), tap.asks()), (None, 3));
    }

    #[test]
    fn the_charge_tap_wakes_on_every_ask_and_not_at_rest() {
        let tap = ChargeTap::new().unwrap();
        let fd = tap.wake_fd().unwrap();
        assert!(!readable(fd), "nothing at rest");
        tap.ask(true);
        assert!(readable(fd));
        tap.drain();
        assert!(!readable(fd));
        tap.ask(true); // the same ask again is a press too
        assert!(readable(fd), "each ask wakes");
    }

    #[test]
    fn the_default_charge_tap_has_no_fd_and_still_counts() {
        let tap = ChargeTap::default();
        assert_eq!(tap.wake_fd(), None);
        tap.ask(true);
        tap.ask(true);
        assert_eq!(tap.asks(), 2);
    }
}
