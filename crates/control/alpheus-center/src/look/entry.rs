//! `Entry`, one line of the Theme tab's list: the wallpaper, then every preset under its display name.

use alpheus_common::theme::presets::PRESETS;

/// The `theme` value for the wallpaper (matugen's colour files).
pub const WALLPAPER: &str = "wallpaper";

/// Human names of the presets, by `PRESETS` name.
const NAMES: [(&str, &str); 15] = [
    ("catppuccin", "Catppuccin"),
    ("gruvbox", "Gruvbox"),
    ("tokyo-night", "Tokyo Night"),
    ("rose-pine", "Rosé Pine"),
    ("everforest", "Everforest"),
    ("kanagawa", "Kanagawa"),
    ("solarized", "Solarized"),
    ("nord", "Nord"),
    ("dracula", "Dracula"),
    ("ember", "Ember"),
    ("glacier", "Glacier"),
    ("ink", "Ink"),
    ("hicon", "High contrast"),
    ("sorbet", "Sorbet"),
    ("phosphor", "Phosphor"),
];

/// One line of the theme list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// `theme.toml`'s value: a `PRESETS` name, or `WALLPAPER`.
    pub key: &'static str,
    pub label: &'static str,
    /// No light variant: "dark only".
    pub dark_only: bool,
}

/// The list: the wallpaper first, then `PRESETS` in order. A preset with no entry in `NAMES`
/// shows under its own name (a test keeps the table whole).
pub fn entries() -> Vec<Entry> {
    let wallpaper = Entry { key: WALLPAPER, label: "Wallpaper (matugen)", dark_only: false };
    let presets = PRESETS.iter().map(|p| {
        let mut label = p.name;
        for (key, human) in NAMES {
            if key == p.name {
                label = human;
                break;
            }
        }
        Entry { key: p.name, label, dark_only: p.light.is_none() }
    });
    std::iter::once(wallpaper).chain(presets).collect()
}
