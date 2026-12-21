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
    //! Nothing is armed at rest: the object builds its timer without a loop handle, so there is
    //! nothing to arm until a pending off is synced.
    use super::*;

    #[test]
    fn nothing_is_armed_at_rest() {
        assert!(!PrivacyApp::new().off_delay.is_armed());
    }
}
