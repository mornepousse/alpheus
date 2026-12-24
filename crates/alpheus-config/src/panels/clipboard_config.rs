//! `ClipboardConfig`, the `[clipboard]` section.

use serde::Deserialize;

/// `[clipboard]`: off by default, read at start.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    pub enabled: bool,
}
