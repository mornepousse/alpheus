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
    /// rather than drawn as a `.notdef` box (`painter/mod.rs`).
    pub fallback: Vec<String>,
}

impl Default for FontConfig {
    fn default() -> Self {
        FontConfig { family: "JetBrainsMono Nerd Font Mono".into(), size: 14.0, fallback: vec!["DejaVu Sans Mono".into()] }
    }
}

impl FontConfig {
    /// What the bar accepts of its font: a size from 6 to 48 px (NaN and infinity are out) and a
    /// family that is not blank. The one check, the daemon's and the programs that only draw.
    pub fn check(&self) -> Result<(), String> {
        if !(6.0..=48.0).contains(&self.size) {
            return Err(format!("font.size {} out of range 6 to 48 px", self.size));
        }
        if self.family.trim().is_empty() {
            return Err("font.family empty".into());
        }
        Ok(())
    }
}

/// `dir/bar.toml`'s `[font]` table; the default on a missing, unreadable or invalid file, or one the bar would refuse (`check`). Other
/// tables and keys are ignored: the programs that only draw (the cards, the lock) ask no more of
/// the file.
pub fn font_config(dir: &Path) -> FontConfig {
    #[derive(Deserialize, Default)]
    struct Bar {
        #[serde(default)]
        font: FontConfig,
    }
    let Ok(text) = crate::files::read::read_bounded(&dir.join("bar.toml")) else { return FontConfig::default() };
    toml::from_str::<Bar>(&text).map(|b| b.font).ok().filter(|f| f.check().is_ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_path::TempPath;

    #[test]
    fn the_font_keys_of_bar_toml_are_read() {
        let dir = TempPath::dir("font-keys");
        let text = "height = 30\n[font]\nfamily = \"Test Mono\"\nsize = 21.0\nfallback = []\n";
        std::fs::write(dir.join("bar.toml"), text).unwrap();
        assert_eq!(font_config(&dir), FontConfig { family: "Test Mono".into(), size: 21.0, fallback: vec![] });
    }
}
