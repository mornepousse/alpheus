//! The privacy indicators' off-delay on the daemon: one timer, the bar's, armed only while an
//! indicator is pending off, popup open or not.
//!
//! Never: let the popup own the timer, or arm it without a pending off (`sync_off` takes the
//! model's deadline, which is None without one).
//!
//! See: docs/features/privacy.md

use super::Privacy;
use crate::deadline::DeadlineTimer;
use crate::state::Msg;
use alpheus_vocab::vocab::CaptureView;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// The privacy module's state on the daemon: the machine (holds, delays, ignore list) and the
/// off-delay's timer. The bar holds only the view of it (`Bar.privacy`), set after each change.
pub(crate) struct PrivacyApp {
    pub(crate) machine: Privacy,
    off_delay: DeadlineTimer,
}

impl PrivacyApp {
    pub(crate) fn new() -> PrivacyApp {
        PrivacyApp { machine: Privacy::new(Vec::new()), off_delay: DeadlineTimer::new() }
    }

    /// The same, ignoring the apps `[privacy] ignore` names.
    pub(crate) fn ignoring(mut self, ignore: Vec<String>) -> PrivacyApp {
        self.machine = Privacy::new(ignore);
        self
    }

    /// Feeds the machine from a sound or compositor message, at `now`; called before the bar
    /// applies it. True when what is shown changed. With `enabled` false (no `privacy` module)
    /// nothing is read or kept. A compositor that is down counts as not casting.
    pub(crate) fn feed(&mut self, m: &Msg, enabled: bool, now: Instant) -> bool {
        if !enabled {
            return false;
        }
        match m {
            Msg::Sound(None) => self.machine.set_sound(None, false, now),
            Msg::Sound(Some(s)) => self.machine.set_sound(s.capture.as_ref(), s.source.map(|v| v.muted).unwrap_or(false), now),
            Msg::Compositor(Some(c)) => self.machine.set_casting(c.casting, c.cast_hold, now),
            Msg::Compositor(None) => self.machine.set_casting(false, Duration::ZERO, now),
            _ => false,
        }
    }

    /// What the bar paints of the machine now.
    pub(crate) fn view(&self) -> CaptureView {
        CaptureView { shown: self.machine.shown().clone(), mic_muted: self.machine.mic_muted() }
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
