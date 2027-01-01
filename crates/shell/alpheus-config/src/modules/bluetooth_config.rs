//! `BluetoothConfig`, the `[bluetooth]` section.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BluetoothConfig {
    /// Draw only the connected glyph (plus the battery percentage when below 25 %), without the
    /// device name (default false).
    pub compact: bool,
}
