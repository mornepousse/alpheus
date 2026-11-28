//! The bar's `[font]` table, read alone: the control center's surface draws with the bar's font
//! without linking the daemon. The daemon parses the same type, so the two cannot drift.
//!
//! Never: read another table of bar.toml, stop on a bad file (default + a fixed warning).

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

/// The font a bar.toml asks for: only `[font]` is read, the other tables are ignored. A missing file
/// is the default without a warning; an unreadable or invalid one (bad TOML, size outside 6 to 48,
/// blank family: the daemon's own checks) is the default and a fixed warning.
pub fn bar_font(path: &Path) -> (FontConfig, Option<String>) {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Tables {
        font: FontConfig,
    }
    let invalid = || (FontConfig::default(), Some("bar.toml: invalid [font], defaults used".to_string()));
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (FontConfig::default(), None),
        Err(_) => (FontConfig::default(), Some("bar.toml: unreadable, defaults used".into())),
        Ok(s) => match toml::from_str::<Tables>(&s) {
            Ok(Tables { font }) if (6.0..=48.0).contains(&font.size) && !font.family.trim().is_empty() => (font, None),
            _ => invalid(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_path::TempPath;

    fn bar_toml(name: &str, content: &str) -> TempPath {
        let p = TempPath::dir(&format!("font-{name}")).below("bar.toml");
        std::fs::write(&p, content).unwrap();
        p
    }

    #[test]
    fn bar_font_reads_only_the_font_table() {
        let p = bar_toml(
            "only",
            "height = 30\n[clock]\nformat = \"x\"\n[unknown]\nk = 1\n[font]\nfamily = \"Some Mono\"\nsize = 12.0\nfallback = []\n",
        );
        let (f, w) = bar_font(&p);
        assert_eq!(f, FontConfig { family: "Some Mono".into(), size: 12.0, fallback: Vec::new() });
        assert_eq!(w, None);
    }

    /// The default family is a product choice the docs and the NixOS fonts name: it changes on
    /// purpose, with them.
    #[test]
    fn the_default_font_is_jetbrains_mono_nerd_font_mono() {
        let d = FontConfig::default();
        assert_eq!(
            (d.family.as_str(), d.size, d.fallback.as_slice()),
            ("JetBrainsMono Nerd Font Mono", 14.0, ["DejaVu Sans Mono".to_string()].as_slice())
        );
    }

    #[test]
    fn a_missing_bar_toml_gives_the_default_font() {
        let (f, w) = bar_font(Path::new("/nonexistent/alpheus/bar.toml"));
        assert_eq!(f, FontConfig::default());
        assert_eq!(w, None);
    }

    #[test]
    fn an_invalid_font_table_gives_the_default_and_a_warning() {
        for text in ["[font]\nsize = \"big\"\n", "[font]\nsize = 2.0\n", "[font]\nfamily = \" \"\n", "[font\n"] {
            let (f, w) = bar_font(&bar_toml("invalid", text));
            assert_eq!(f, FontConfig::default(), "{text}");
            assert_eq!(w.as_deref(), Some("bar.toml: invalid [font], defaults used"), "{text}");
        }
    }
}
