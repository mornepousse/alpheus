//! `MediaConfig`, the `[media]` section, and its check.

use serde::Deserialize;

/// The narrowest and widest `[media] title_max`, in cells.
pub const TITLE_MAX_MIN: u16 = 8;
pub const TITLE_MAX_MAX: u16 = 80;

/// `[media]`: the title's width in the bar, and the players never shown.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaConfig {
    /// Cells of the title in the bar (8 to 80), "…" included.
    pub title_max: u16,
    /// Substrings of a player's bus name: that player is never queried. playerctld is always
    /// ignored, whatever this holds.
    pub ignore: Vec<String>,
}

impl Default for MediaConfig {
    fn default() -> Self {
        MediaConfig { title_max: 30, ignore: vec!["kdeconnect".into()] }
    }
}

pub(crate) fn check_media(media: &MediaConfig) -> Result<(), String> {
    if !(TITLE_MAX_MIN..=TITLE_MAX_MAX).contains(&media.title_max) {
        return Err(format!("media.title_max {} out of range {TITLE_MAX_MIN} to {TITLE_MAX_MAX} cells", media.title_max));
    }
    Ok(())
}
