//! `Ignoring`, a capture without the ignored names.

use crate::privacy::holders::Holders as _;
use alpheus_vocab::privacy::capture::Capture;

/// A capture without the ignored apps.
pub(crate) trait Ignoring {
    /// The same capture without the ignored app names, compared whole and without regard to case.
    fn without(&self, ignore: &[String]) -> Capture;
}

impl Ignoring for Capture {
    fn without(&self, ignore: &[String]) -> Capture {
        Capture { mic: self.mic.without(ignore), camera: self.camera.without(ignore), screen: self.screen.without(ignore) }
    }
}
