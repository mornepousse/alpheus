//! `VolumeConfig`, the `[volume]` section.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VolumeConfig {
    /// Draw only the volume/muted glyph, without the percentage or the word `muted` (default false).
    pub compact: bool,
}
