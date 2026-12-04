//! What the card is drawn with: the font from bar.toml's `[font]`, the row height, the colour of
//! each tone.
//!
//! Never:
//! - read anything of bar.toml but `[font]`: the prompt is not the bar's configuration.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::path::Path;

use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::{Rgb, Roles};
use serde::Deserialize;

use crate::card::Tone;

/// Logical px of one row: the bar's default height, so the card's text is the launcher's.
pub const ROW_HEIGHT: u32 = 22;

/// `dir/bar.toml`'s `[font]` table; the default on a missing, unreadable or invalid file. Other
/// tables and keys are ignored.
pub fn font_config(dir: &Path) -> FontConfig {
    #[derive(Deserialize, Default)]
    struct Bar {
        #[serde(default)]
        font: FontConfig,
    }
    let Ok(text) = std::fs::read_to_string(dir.join("bar.toml")) else { return FontConfig::default() };
    toml::from_str::<Bar>(&text).map(|b| b.font).unwrap_or_default()
}

/// The ink of a tone and whether it is bold.
pub fn tone_style(tone: Tone, roles: &Roles) -> (Rgb, bool) {
    match tone {
        Tone::Title => (roles.fg, true),
        Tone::Text => (roles.fg, false),
        Tone::Dim => (roles.fg_dim, false),
        Tone::Error => (roles.error, false),
        Tone::Selected => (roles.accent, false),
    }
}

#[cfg(test)]
mod tests;
