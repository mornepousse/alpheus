//! The media popup's redraw tick on the daemon: one timer, armed only while the popup is open (or
//! the panel shows its card) and the active player plays, up to the track's end.
//!
//! Never: arm the tick at rest, or for a paused player (`sync_tick` takes `due` from
//! `popup::player_tick`, which says None for both); move an armed tick that is still ahead.
//!
//! See: docs/features/media.md, docs/decisions.md ("The media popup computes the position, and
//! reads it only while open")

use crate::deadline::DeadlineTimer;
use crate::features::media::popup::next_deadline;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// The media module's state on the daemon: its tick.
pub(crate) struct MediaApp {
    tick: DeadlineTimer,
}

impl MediaApp {
    pub(crate) fn new() -> MediaApp {
        MediaApp { tick: DeadlineTimer::new() }
    }

    /// Arms the tick `due` from `now` (None: none is due, so the tick is removed); one armed and
    /// still ahead is kept.
    pub(crate) fn sync_tick<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        due: Option<Duration>,
        now: Instant,
        fire: fn(&mut D, Instant),
    ) {
        self.tick.sync_opt(handle, next_deadline(due, self.tick.deadline(), now), fire);
    }

    /// Called first by the tick's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.tick.fired();
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the tick's life: armed while a redraw is due, removed otherwise, never at rest.
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;

    fn noop(_: &mut (), _: Instant) {}

    #[test]
    fn nothing_is_armed_at_rest() {
        assert!(!MediaApp::new().tick.is_armed());
    }

    #[test]
    fn the_tick_is_armed_only_while_a_redraw_is_due() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let (mut m, now) = (MediaApp::new(), Instant::now());
        m.sync_tick(Some(&l.handle()), None, now, noop);
        assert!(!m.tick.is_armed(), "no redraw due: no tick");
        m.sync_tick(Some(&l.handle()), Some(Duration::from_secs(1)), now, noop);
        assert_eq!(m.tick.deadline(), Some(now + Duration::from_secs(1)));
        m.sync_tick(Some(&l.handle()), Some(Duration::from_secs(1)), now + Duration::from_millis(300), noop);
        assert_eq!(m.tick.deadline(), Some(now + Duration::from_secs(1)), "one still ahead is kept");
        m.sync_tick(Some(&l.handle()), None, now, noop);
        assert!(!m.tick.is_armed(), "paused or closed: removed");
        m.sync_tick(Some(&l.handle()), Some(Duration::from_secs(1)), now, noop);
        m.fired();
        assert!(!m.tick.is_armed(), "fired: gone until synced again");
    }
}
