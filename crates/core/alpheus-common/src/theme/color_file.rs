//! A colour file's text read into `Roles`: the 16 roles required, a missing hue derived from the accent.

use super::hues::{HUE_NAMES, Hues};
use super::mode::Mode;
use super::presets;
use super::rgb::{Rgb, parse_hex};
use super::roles::{ROLE_NAMES, Roles};

/// Catppuccin Mocha's red, peach, yellow, green, teal, blue and mauve: the
/// reference hues of a dark colour file that carries none.
const HUES_DARK: Hues = Hues {
    red: Rgb(0xf3, 0x8b, 0xa8),
    orange: Rgb(0xfa, 0xb3, 0x87),
    yellow: Rgb(0xf9, 0xe2, 0xaf),
    green: Rgb(0xa6, 0xe3, 0xa1),
    cyan: Rgb(0x94, 0xe2, 0xd5),
    blue: Rgb(0x89, 0xb4, 0xfa),
    purple: Rgb(0xcb, 0xa6, 0xf7),
};

/// The same seven for a light colour file: Catppuccin Latte as the preset ships it, with the orange,
/// yellow and green darkened to reach 3:1 on a light bar (raw Latte does not).
const HUES_LIGHT: Hues = presets::classic::CATPPUCCIN_LIGHT.hues;

/// How far a derived hue moves toward the accent: 30 %.
const HUE_MIX: u16 = 30;

/// `c` mixed `HUE_MIX` % toward `toward`: per 8-bit channel, linear in the
/// sRGB values (not in linear light), rounded to nearest.
fn mix_toward(c: Rgb, toward: Rgb) -> Rgb {
    let m = |a: u8, b: u8| ((u16::from(a) * (100 - HUE_MIX) + u16::from(b) * HUE_MIX + 50) / 100) as u8;
    Rgb(m(c.0, toward.0), m(c.1, toward.1), m(c.2, toward.2))
}

/// A colour file's text: the 16 role keys, all required, and optionally the
/// seven hue keys (`red` … `purple`); a missing hue is Catppuccin's
/// (Mocha for dark, the contrast-fixed Latte of the preset for light) mixed 30 % toward `accent`. Unknown keys
/// are ignored. The 7-key form of 0.4.5 and before (`bg fg accent muted surface error ok`) is refused as
/// any file with a role missing. Err: one human line.
pub fn parse_colors(text: &str, mode: Mode) -> Result<Roles, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.message().trim().to_string())?;
    let color = |key: &str| -> Result<Option<Rgb>, String> {
        match table.get(key) {
            None => Ok(None),
            Some(toml::Value::String(s)) => {
                parse_hex(s).map(Some).ok_or_else(|| format!("{key}: invalid colour {s:?} (expected \"#rrggbb\")"))
            }
            Some(_) => Err(format!("{key}: expected a \"#rrggbb\" string")),
        }
    };
    let mut roles = Roles::default();
    for name in ROLE_NAMES {
        let c = color(name)?.ok_or_else(|| format!("missing role {name:?}"))?;
        if let Some(slot) = roles.slot(name) {
            *slot = c;
        }
    }
    // Each missing hue is derived from the accent.
    let reference = match mode {
        Mode::Dark => HUES_DARK,
        Mode::Light => HUES_LIGHT,
    };
    let mut hues = reference;
    for name in HUE_NAMES {
        if let Some(slot) = hues.slot(name) {
            *slot = match color(name)? {
                Some(c) => c,
                None => mix_toward(*slot, roles.accent),
            };
        }
    }
    roles.hues = hues;
    Ok(roles)
}
