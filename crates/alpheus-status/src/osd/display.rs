//! The on-screen display's model: when a change shows the pill, and what the pill says.
//!
//! Never:
//! - talk to Wayland, read a file, start a thread or run a command: texts and times are handed in,
//!   so a test can pass any of them;
//! - read the clock: every method takes `now`;
//! - panic (a guardrail checks).
//!
//! See: docs/features/osd.md and docs/decisions.md
//! ("The microphone pill shows only when its mute flips", "A sound change within a second of a
//! start or a new default device shows nothing", "The OSD counts a volume change in whole
//! percent", "Brightness is shown on request, read once", "An OSD kind is opt-in and brings the
//! source it reads").

use crate::osd::heard::Heard;
use crate::osd::passive::kinds::Kinds;
use crate::osd::pill::Pill;
use crate::osd::watch::Watch;
use alpheus_config::notify::osd_config::OsdConfig;
use alpheus_sources::sound::sound_state::SoundState;
use std::time::Duration;
use std::time::Instant;

/// The OSD's state: its trigger memory, and the pill shown with its deadline (None at rest).
#[derive(Debug, Clone, Default)]
pub struct Osd {
    pub watch: Watch,
    pub kinds: Kinds,
    shown: Option<(Pill, Instant)>,
}

impl Osd {
    /// A sound message through the trigger rules, which need to know whether the sink's name card
    /// is on screen (a change inside its grace then updates it).
    pub fn sound(&mut self, s: Option<&SoundState>, now: Instant) -> Heard {
        // The card is on screen while the shown pill is a sink card whose deadline is not reached.
        let card = matches!(&self.shown, Some((Pill::Sink { .. }, until)) if now < *until);
        self.watch.sound(s, now, card)
    }

    /// Shows `pill` (replacing any other) until `now + timeout`.
    pub fn show(&mut self, pill: Pill, now: Instant, timeout: Duration) {
        self.shown = Some((pill, now + timeout));
    }

    /// The pill that is shown now, if any.
    pub fn shown(&self) -> Option<&Pill> {
        // The pattern `|(pill, _)|` takes the pill out of the pair (pill, deadline).
        self.shown.as_ref().map(|(pill, _)| pill)
    }

    /// When the pill that is shown must go; None at rest.
    pub fn deadline(&self) -> Option<Instant> {
        self.shown.as_ref().map(|(_, until)| *until)
    }

    /// Hides the pill when its deadline is reached; true when it did.
    pub fn expire(&mut self, now: Instant) -> bool {
        match self.deadline() {
            Some(until) if until <= now => {
                self.shown = None;
                true
            }
            _ => false,
        }
    }

    /// Hides the pill whatever its deadline (its surface went away).
    pub fn hide(&mut self) {
        self.shown = None;
    }
}

/// How long the pill stays after the last change (`[osd] timeout_ms`).
pub fn timeout(cfg: &OsdConfig) -> Duration {
    Duration::from_millis(u64::from(cfg.timeout_ms))
}
