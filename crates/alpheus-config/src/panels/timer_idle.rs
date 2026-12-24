//! `TimerIdle`, what the timer module shows when no timer runs.

use serde::Deserialize;

/// The chip when nothing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TimerIdle {
    /// One dim glyph, so the mouse can reach the popup.
    #[default]
    Glyph,
    /// Nothing drawn.
    Hidden,
}
