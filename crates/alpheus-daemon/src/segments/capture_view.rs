//! What the bar paints of the privacy indicators: a plain view, set by the daemon after each change.
//!
//! See: docs/features/privacy.md

use alpheus_vocab::vocab::Capture;

/// What the bar paints of the privacy indicators: what is shown and whether the default source is
/// muted. The machine that merges, holds and delays lives in the daemon; the bar holds only this.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptureView {
    shown: Capture,
    mic_muted: bool,
}

impl CaptureView {
    pub fn new(shown: Capture, mic_muted: bool) -> CaptureView {
        CaptureView { shown, mic_muted }
    }

    /// What is shown now.
    pub fn shown(&self) -> &Capture {
        &self.shown
    }

    /// The default source is muted: the microphone's glyph is drawn dim.
    pub fn mic_muted(&self) -> bool {
        self.mic_muted
    }
}
