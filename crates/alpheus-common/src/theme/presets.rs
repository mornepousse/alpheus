//! Compiled-in themes: fifteen families, each a dark half and (but
//! for Nord, Dracula and Phosphor) a light half of the 16 roles, taken from the
//! official palettes (the last six are alpheus's own designs). Role
//! choices follow Catppuccin's UI style guide and map the other families by
//! analogy. Where an official
//! colour failed the contrast test, the nearest passing palette colour is
//! used and the comment says so. Each half also carries the seven named hues
//! from the same palette. About 1.9 KB of read-only data in all.
//!
//! Never:
//! - ship a preset that cannot be read: `every_preset_is_legible_in_both_modes`,
//!   `fg_is_legible_on_raised_and_pill_bg`, `the_new_presets_pass_the_extra_ratios` and
//!   `on_accent_is_legible_on_every_hue` check every pair, in both modes;
//! - grow: a `Roles` is 69 bytes and a `Preset` at most 160 (`a_preset_is_a_few_hundred_bytes`),
//!   so an unused preset is read-only data and nothing more.
//!
//! See: docs/features/themes.md ("Rules it keeps", "What it costs"), docs/configuration.md
//! ("Presets").

use super::{Rgb, Roles};
use classic::*;
use own::*;

mod classic;
mod own;

pub(crate) use classic::CATPPUCCIN_DARK;
pub(in crate::theme) use classic::CATPPUCCIN_LIGHT;

/// One theme family: its dark half, and its light half when it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub name: &'static str,
    pub dark: Roles,
    pub light: Option<Roles>,
}

/// `0xrrggbb` → colour, at compile time.
const fn h(x: u32) -> Rgb {
    Rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

const CATPPUCCIN: Preset = Preset { name: "catppuccin", dark: CATPPUCCIN_DARK, light: Some(CATPPUCCIN_LIGHT) };
const GRUVBOX: Preset = Preset { name: "gruvbox", dark: GRUVBOX_DARK, light: Some(GRUVBOX_LIGHT) };
const TOKYO_NIGHT: Preset = Preset { name: "tokyo-night", dark: TOKYO_NIGHT_DARK, light: Some(TOKYO_NIGHT_LIGHT) };
const ROSE_PINE: Preset = Preset { name: "rose-pine", dark: ROSE_PINE_DARK, light: Some(ROSE_PINE_LIGHT) };
const EVERFOREST: Preset = Preset { name: "everforest", dark: EVERFOREST_DARK, light: Some(EVERFOREST_LIGHT) };
const KANAGAWA: Preset = Preset { name: "kanagawa", dark: KANAGAWA_DARK, light: Some(KANAGAWA_LIGHT) };
const SOLARIZED: Preset = Preset { name: "solarized", dark: SOLARIZED_DARK, light: Some(SOLARIZED_LIGHT) };
const NORD: Preset = Preset { name: "nord", dark: NORD_DARK, light: None };
const DRACULA: Preset = Preset { name: "dracula", dark: DRACULA_DARK, light: None };
const EMBER: Preset = Preset { name: "ember", dark: EMBER_DARK, light: Some(EMBER_LIGHT) };
const GLACIER: Preset = Preset { name: "glacier", dark: GLACIER_DARK, light: Some(GLACIER_LIGHT) };
const INK: Preset = Preset { name: "ink", dark: INK_DARK, light: Some(INK_LIGHT) };
const HICON: Preset = Preset { name: "hicon", dark: HICON_DARK, light: Some(HICON_LIGHT) };
const SORBET: Preset = Preset { name: "sorbet", dark: SORBET_DARK, light: Some(SORBET_LIGHT) };
const PHOSPHOR: Preset = Preset { name: "phosphor", dark: PHOSPHOR_DARK, light: None };

/// Every compiled-in theme, in the order the docs and the Theme tab list them.
pub static PRESETS: &[Preset] = &[
    CATPPUCCIN,
    GRUVBOX,
    TOKYO_NIGHT,
    ROSE_PINE,
    EVERFOREST,
    KANAGAWA,
    SOLARIZED,
    NORD,
    DRACULA,
    EMBER,
    GLACIER,
    INK,
    HICON,
    SORBET,
    PHOSPHOR,
];

/// The default theme, and every fallback's.
pub(crate) const DEFAULT_PRESET: &Preset = &CATPPUCCIN;

/// The preset called exactly `name` (case-sensitive), if any.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

#[cfg(test)]
mod tests;
