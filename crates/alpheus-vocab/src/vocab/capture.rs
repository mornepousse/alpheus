//! What is captured right now: the three indicators of the privacy module, and their glyphs.
//!
//! See: docs/features/privacy.md

use super::Indicator;

// The glyphs are Material Design icons of the Nerd Font: microphone, camera and monitor_screenshot.
pub const MIC: char = '\u{f036c}';
pub const CAMERA: char = '\u{f0100}';
pub const SCREEN: char = '\u{f0379}';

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
}

/// What the bar paints of the privacy indicators: what is shown and whether the default source is
/// muted. The machine that merges, holds and delays lives in the daemon; the bar holds only this.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptureView {
    pub shown: Capture,
    pub mic_muted: bool,
}
