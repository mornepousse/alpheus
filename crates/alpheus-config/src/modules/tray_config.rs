//! `TrayConfig`, the `[tray]` section, and the check of its icons.

use crate::modules::passive::Passive;
use alpheus_base::width::text_width;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Most `[tray.icons]` entries accepted.
pub const TRAY_ICONS_MAX: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrayConfig {
    pub passive: Passive,
    /// Overrides of the built-in glyph table, keyed like it (lower-cased at
    /// load): a key matched as a substring of the item's Id, IconName,
    /// tooltip title or process name, a glyph of one or two cells. Two keys
    /// differing only by case are an error (never one picked silently).
    pub icons: BTreeMap<String, String>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        TrayConfig { passive: Passive::Dim, icons: BTreeMap::new() }
    }
}

/// `[tray.icons]` checked and its keys lower-cased: at most
/// `TRAY_ICONS_MAX` entries, no blank key, no blanks around a key, no two
/// keys differing only by case, each glyph one or two cells with no
/// control character.
pub(crate) fn tray_icons(raw: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    if raw.len() > TRAY_ICONS_MAX {
        return Err(format!("tray.icons: {} entries, at most {TRAY_ICONS_MAX}", raw.len()));
    }
    let mut icons = BTreeMap::new();
    for (key, glyph) in raw {
        if key.trim().is_empty() {
            return Err("tray.icons: empty key".into());
        }
        if key.trim() != key {
            return Err(format!("tray.icons.{key:?}: blanks around the key (the needle would never match)"));
        }
        if key.chars().any(char::is_control) {
            return Err(format!("tray.icons.{key:?}: a control character in the key (the needle would never match)"));
        }
        if glyph.chars().any(char::is_control) || !(1..=2).contains(&text_width(&glyph)) {
            return Err(format!("tray.icons.{key:?}: expected a glyph of one or two cells, got {glyph:?}"));
        }
        let lower = key.to_lowercase();
        if icons.insert(lower, glyph).is_some() {
            return Err(format!("tray.icons.{key:?}: another key differs from it only by case"));
        }
    }
    Ok(icons)
}
