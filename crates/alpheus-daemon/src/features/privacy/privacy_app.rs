//! The privacy indicators' off-delay on the daemon: one timer, the bar's, armed only while an
//! indicator is pending off, popup open or not.
//!
//! Never: let the popup own the timer, or arm it without a pending off (`sync_off` takes the
//! model's deadline, which is None without one).
//!
//! See: docs/features/privacy.md

use crate::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;

/// The privacy module's state on the daemon: the off-delay's timer.
pub(crate) struct PrivacyApp {
    off_delay: DeadlineTimer,
}

impl PrivacyApp {
    pub(crate) fn new() -> PrivacyApp {
        PrivacyApp { off_delay: DeadlineTimer::new() }
    }

    /// Arms the timer at the earliest pending off, removes it when there is none.
    pub(crate) fn sync_off<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, at: Option<Instant>, fire: fn(&mut D, Instant)) {
        self.off_delay.sync_opt(handle, at, fire);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.off_delay.fired();
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the off-delay's life: nothing at rest, armed only while an off is pending.
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;
    use std::time::Duration;

    fn noop(_: &mut (), _: Instant) {}

    #[test]
    fn the_off_delay_exists_only_while_an_indicator_is_pending_off() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let mut p = PrivacyApp::new();
        assert!(!p.off_delay.is_armed(), "nothing armed at rest");
        p.sync_off(Some(&l.handle()), None, noop);
        assert!(!p.off_delay.is_armed(), "no pending off: no timer");
        p.sync_off(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(1)), noop);
        assert!(p.off_delay.is_armed());
        p.fired();
        assert!(!p.off_delay.is_armed(), "fired: gone until synced again");
        p.sync_off(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(1)), noop);
        p.sync_off(Some(&l.handle()), None, noop);
        assert!(!p.off_delay.is_armed(), "the off came: removed");
    }
}
