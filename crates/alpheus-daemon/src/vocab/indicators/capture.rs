//! What is captured right now: the three indicators of the privacy module.
//!
//! See: docs/features/privacy.md

use super::Indicator;

/// What is captured right now, as the graph says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capture {
    pub mic: Indicator,
    pub camera: Indicator,
    pub screen: Indicator,
}

impl Capture {
    pub fn is_empty(&self) -> bool {
        !self.mic.active() && !self.camera.active() && !self.screen.active()
    }

    /// The same capture without the ignored app names, compared whole and without regard to case.
    pub fn without(&self, ignore: &[String]) -> Capture {
        Capture { mic: self.mic.without(ignore), camera: self.camera.without(ignore), screen: self.screen.without(ignore) }
    }
}
