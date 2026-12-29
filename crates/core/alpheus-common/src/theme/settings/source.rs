//! `ThemeSource`, `theme` in theme.toml: a preset or the wallpaper's colour files.

/// `theme` in theme.toml.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeSource {
    /// A compiled-in preset, by its name in `PRESETS`.
    Preset(&'static str),
    /// matugen's colors.toml / colors-light.toml.
    Wallpaper,
}
