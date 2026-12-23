//! `DisplaysConfig`, the `[displays]` section.

use serde::Deserialize;
use std::path::PathBuf;

/// `[displays]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplaysConfig {
    /// Apply the profile whose screens are exactly the connected ones when they change.
    pub auto: bool,
    /// Where the DRM connectors are listed: a screen whose card is driven by `evdi` is DisplayLink.
    pub drm_dir: PathBuf,
}

impl Default for DisplaysConfig {
    fn default() -> Self {
        DisplaysConfig { auto: true, drm_dir: PathBuf::from("/sys/class/drm") }
    }
}
