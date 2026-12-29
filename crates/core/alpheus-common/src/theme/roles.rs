//! `Roles`, the 16 named roles and the hues beside them, and their names in field order.

use super::hues::Hues;
use super::presets;
use super::rgb::Rgb;

/// Role names in field order: the keys of a 16-role colour file and of
/// `[colors]` in theme.toml.
pub const ROLE_NAMES: [&str; 16] = [
    "bar_bg",
    "pill_bg",
    "popup_bg",
    "raised",
    "selection",
    "fg",
    "fg_dim",
    "on_accent",
    "accent",
    "accent_container",
    "accent2",
    "accent2_container",
    "ok",
    "warn",
    "error",
    "urgent",
];

/// `fg_dim`'s weight in the border colour: 40 % of 255.
const BORDER_ALPHA: u16 = 102;

/// The 16 colour roles and the 7 hues. The frame
/// colour is not a role: it is derived from `fg_dim` by `border_over`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roles {
    pub bar_bg: Rgb,
    pub pill_bg: Rgb,
    pub popup_bg: Rgb,
    pub raised: Rgb,
    pub selection: Rgb,
    pub fg: Rgb,
    pub fg_dim: Rgb,
    pub on_accent: Rgb,
    pub accent: Rgb,
    pub accent_container: Rgb,
    pub accent2: Rgb,
    pub accent2_container: Rgb,
    pub ok: Rgb,
    pub warn: Rgb,
    pub error: Rgb,
    pub urgent: Rgb,
    pub hues: Hues,
}

impl Roles {
    /// fg_dim at 40 % over `bg`, rounded: frames and borders.
    pub fn border_over(&self, bg: Rgb) -> Rgb {
        let mix = |f: u8, b: u8| ((u16::from(f) * BORDER_ALPHA + u16::from(b) * (255 - BORDER_ALPHA) + 127) / 255) as u8;
        Rgb(mix(self.fg_dim.0, bg.0), mix(self.fg_dim.1, bg.1), mix(self.fg_dim.2, bg.2))
    }

    /// The field named `name` (one of `ROLE_NAMES`), None otherwise.
    pub(crate) fn slot(&mut self, name: &str) -> Option<&mut Rgb> {
        Some(match name {
            "bar_bg" => &mut self.bar_bg,
            "pill_bg" => &mut self.pill_bg,
            "popup_bg" => &mut self.popup_bg,
            "raised" => &mut self.raised,
            "selection" => &mut self.selection,
            "fg" => &mut self.fg,
            "fg_dim" => &mut self.fg_dim,
            "on_accent" => &mut self.on_accent,
            "accent" => &mut self.accent,
            "accent_container" => &mut self.accent_container,
            "accent2" => &mut self.accent2,
            "accent2_container" => &mut self.accent2_container,
            "ok" => &mut self.ok,
            "warn" => &mut self.warn,
            "error" => &mut self.error,
            "urgent" => &mut self.urgent,
            _ => return None,
        })
    }
}

/// Catppuccin Mocha, the default theme's dark half.
impl Default for Roles {
    fn default() -> Self {
        presets::classic::CATPPUCCIN_DARK
    }
}
