//! `CategoryConfig`, one `[[tools.category]]` table.

use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CategoryConfig {
    pub name: String,
    /// One character; absent: a generic folder glyph.
    pub icon: Option<String>,
    pub order: Option<u16>,
}
