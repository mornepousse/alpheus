//! The bar's `[font]` table: the type the daemon parses.

use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FontConfig {
    /// Monospace family; absent from the system: another monospace one.
    pub family: String,
    /// Size in logical px.
    pub size: f32,
    /// Fallback families for characters `family` lacks (emoji, CJK, odd
    /// window-title symbols…), tried in order. Defaults to DejaVu Sans
    /// Mono, a small font (4 faces, only its regular and bold ones ever
    /// loaded) shipped alongside alpheus specifically to cover the symbols
    /// a Nerd Font window manager or terminal likes to put in a title (✳,
    /// ◐◓◑◒…) that JetBrainsMono Nerd Font Mono itself does not have; each
    /// added or removed family costs at most its regular and bold faces (`useful_faces`),
    /// `[]` disables fallback entirely. A character that still has no
    /// glyph anywhere (checked family then every fallback) is masked
    /// rather than drawn as a `.notdef` box (`painter.rs`).
    pub fallback: Vec<String>,
}

impl Default for FontConfig {
    fn default() -> Self {
        FontConfig { family: "JetBrainsMono Nerd Font Mono".into(), size: 14.0, fallback: vec!["DejaVu Sans Mono".into()] }
    }
}

/// `dir/bar.toml`'s `[font]` table; the default on a missing, unreadable or invalid file. Other
/// tables and keys are ignored: the programs that only draw (the cards, the lock) ask no more of
/// the file.
pub fn font_config(dir: &Path) -> FontConfig {
    #[derive(Deserialize, Default)]
    struct Bar {
        #[serde(default)]
        font: FontConfig,
    }
    let Ok(text) = std::fs::read_to_string(dir.join("bar.toml")) else { return FontConfig::default() };
    toml::from_str::<Bar>(&text).map(|b| b.font).unwrap_or_default()
}
