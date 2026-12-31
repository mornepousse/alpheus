//! `KeyboardConfig`, the `[keyboard]` section.

use serde::Deserialize;

/// `[keyboard]`: how the keyboard module draws the layout and the mode.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyboardConfig {
    /// `English (US)` → `us` (`alpheus_common::text::short_layout`); false: the full name.
    pub short: bool,
    /// The bind mode after the layout when it is not `default`.
    pub show_mode: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        KeyboardConfig { short: true, show_mode: true }
    }
}
