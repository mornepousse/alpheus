//! theme.toml, and the resolver that turns it and the wallpaper colour files into `Roles`.
//!
//! The file says which theme, which mode, how the modules take the hues, and the per-role and
//! per-hue overrides. The resolver turns them and the wallpaper colour files into `Roles`,
//! with its fallbacks (one line each, never fatal; docs/decisions.md "A bad theme input falls back
//! one line at a time, and a reload keeps the colours"); and the portal's
//! `color-scheme` value. Pure apart from reading the files it is given.
//!
//! Never:
//! - be fatal: an unknown key, a bad colour or a missing light half falls back with one line each
//!   (docs/features/themes.md, "Configuration");
//! - read a file it was not given: the resolver takes the texts, which is what lets the tests drive
//!   it without a configuration directory.
//!
//! See: docs/features/themes.md, docs/configuration.md (`theme.toml`).

pub mod mode_setting;
pub mod module_colors;
pub mod resolved;
pub mod source;
pub mod style;
pub mod theme_settings;

use super::hues::HUE_NAMES;
use super::presets::{self, DEFAULT_PRESET, PRESETS};
use super::rgb::{Rgb, parse_hex};
use super::roles::{ROLE_NAMES, Roles};
use super::saved::ThemeSaved;
use mode_setting::ModeSetting;
use module_colors::ModuleColors;
use source::ThemeSource;
use std::path::Path;
use style::BarStyle;
use theme_settings::ThemeSettings;

pub const THEME_FILE: &str = "theme.toml";

pub const DARK_FILE: &str = "colors.toml";

pub const LIGHT_FILE: &str = "colors-light.toml";

/// `opacity` in theme.toml: under `ghost`, its veil's alpha is half of it.
pub const OPACITY_DEFAULT: f32 = 0.8;

/// The lowest `opacity`; below, clamped with one warning.
pub const OPACITY_MIN: f32 = 0.3;

/// The highest `opacity`; above, clamped with one warning.
pub const OPACITY_MAX: f32 = 1.0;

// The same bounds in f64, the type TOML reads: clamping in f32 would turn `0.3` into a warning
// (0.3 in f32 is 0.30000001…, not the 0.3 the file holds).
const OPACITY_MIN_F64: f64 = 0.3;

const OPACITY_MAX_F64: f64 = 1.0;

/// The most a theme or colour file may hold: far above any real one, so a `/dev/zero` named as a
/// theme file cannot grow the daemon.
pub const MAX_FILE: u64 = 64 * 1024;

/// Validated `[colors]` entries, in file order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Overrides(Vec<(&'static str, Rgb)>);

impl Overrides {
    /// Every override onto `roles`, a role or a hue.
    pub(crate) fn apply(&self, roles: &mut Roles) {
        for (name, c) in &self.0 {
            if let Some(slot) = roles.slot(name) {
                *slot = *c;
            } else if let Some(slot) = roles.hues.slot(name) {
                *slot = *c;
            }
        }
    }
}

/// "catppuccin, gruvbox, …, dracula": for the unknown-theme line.
fn known() -> String {
    PRESETS.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")
}

/// "flat", "islands", …: for the bad-style line.
fn style_names() -> String {
    BarStyle::ALL.iter().map(|s| format!("{:?}", s.name())).collect::<Vec<_>>().join(", ")
}

/// theme.toml's text. Warnings: one line each, never fatal; whatever is
/// valid is kept. No `theme` key → catppuccin (`load_settings` applies the
/// wallpaper rule on top).
///
/// Production goes through `load_settings`; this stays public (hidden) for the tests of the crates.
#[doc(hidden)]
pub fn parse_settings(text: &str) -> (ThemeSettings, Vec<String>) {
    parse_settings_or(text, ThemeSource::Preset(DEFAULT_PRESET.name))
}

/// `parse_settings`, with `source` when the text has no `theme` key at
/// all. An unknown or invalid `theme` still means catppuccin.
fn parse_settings_or(text: &str, source: ThemeSource) -> (ThemeSettings, Vec<String>) {
    let mut s = ThemeSettings { source, ..ThemeSettings::default() };
    let mut w = Vec::new();
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => return (s, vec![format!("invalid {THEME_FILE}: {}", e.message().trim())]),
    };
    for (key, value) in &table {
        apply_key(&mut s, &mut w, key, value);
    }
    (s, w)
}

/// One key of theme.toml (or of the settings file's `[theme]`) laid over `s`; a bad value is a
/// warning and leaves what was, or the key's documented fallback. The one place the keys are read.
pub fn apply_key(s: &mut ThemeSettings, w: &mut Vec<String>, key: &str, value: &toml::Value) {
    match key {
        "theme" => set_source(s, w, value),
        "mode" => match value.as_str().and_then(ModeSetting::from_name) {
            Some(mode) => s.mode = mode,
            None => w.push(format!("{THEME_FILE}: mode must be \"auto\", \"dark\" or \"light\", got {value}; using \"auto\"")),
        },
        "module_colors" => match value.as_str().and_then(ModuleColors::from_name) {
            Some(colors) => s.module_colors = colors,
            None => w.push(format!(
                "{THEME_FILE}: module_colors must be \"none\", \"icons\", \"full\" or \"pills\", got {value}; using \"icons\""
            )),
        },
        "style" => match value.as_str().and_then(BarStyle::from_name) {
            Some(style) => s.style = style,
            None => w.push(format!("{THEME_FILE}: style must be one of {}, got {value}; using \"flat\"", style_names())),
        },
        "opacity" => set_opacity(s, w, value),
        "colors" => set_colors(s, w, value),
        other => w.push(format!("{THEME_FILE}: unknown key {other:?}, ignored")),
    }
}

/// `theme = "..."`: the wallpaper, a preset, or the default one (with a warning) when it is neither.
fn set_source(s: &mut ThemeSettings, w: &mut Vec<String>, value: &toml::Value) {
    let fallback = DEFAULT_PRESET.name;
    match value.as_str() {
        Some("wallpaper") => s.source = ThemeSource::Wallpaper,
        Some(name) => {
            if let Some(p) = presets::preset(name) {
                s.source = ThemeSource::Preset(p.name);
            } else {
                s.source = ThemeSource::Preset(fallback);
                w.push(format!("{THEME_FILE}: unknown theme {name:?}, using {fallback:?} (known: {}, wallpaper)", known()));
            }
        }
        None => {
            s.source = ThemeSource::Preset(fallback);
            w.push(format!("{THEME_FILE}: theme must be a string, using {fallback:?}"));
        }
    }
}

/// `opacity = n`: clamped to its range (with a warning when it was outside), a warning when it is no number.
fn set_opacity(s: &mut ThemeSettings, w: &mut Vec<String>, value: &toml::Value) {
    match value.as_float().or_else(|| value.as_integer().map(|i| i as f64)) {
        Some(v) if !v.is_nan() => {
            let clamped = v.clamp(OPACITY_MIN_F64, OPACITY_MAX_F64);
            if !(OPACITY_MIN_F64..=OPACITY_MAX_F64).contains(&v) {
                w.push(format!("{THEME_FILE}: opacity {v} is outside 0.3..=1.0, using {clamped}"));
            }
            s.opacity = clamped as f32;
        }
        _ => w.push(format!("{THEME_FILE}: opacity must be a number from 0.3 to 1.0, got {value}; using {OPACITY_DEFAULT}")),
    }
}

/// `[colors]`: each role or hue override that is a `#rrggbb`; the rest are ignored with a warning.
fn set_colors(s: &mut ThemeSettings, w: &mut Vec<String>, value: &toml::Value) {
    let Some(colors) = value.as_table() else {
        w.push(format!("{THEME_FILE}: colors must be a table ([colors]), ignored"));
        return;
    };
    for (role, v) in colors {
        match ROLE_NAMES.iter().chain(&HUE_NAMES).find(|n| **n == role.as_str()) {
            None => w.push(format!("{THEME_FILE}: [colors] {role:?} is not a role or a hue, ignored")),
            Some(name) => match v.as_str().and_then(parse_hex) {
                Some(c) => s.overrides.0.push((*name, c)),
                None => {
                    w.push(format!("{THEME_FILE}: [colors] {role:?}: invalid colour {v} (expected \"#rrggbb\"), ignored"));
                }
            },
        }
    }
}

/// The theme when theme.toml names none: the
/// wallpaper when matugen's colors.toml exists (a user who keeps matugen's colors keeps following
/// the wallpaper without writing a theme file); else catppuccin.
fn default_source(dir: &Path) -> ThemeSource {
    if dir.join(DARK_FILE).is_file() { ThemeSource::Wallpaper } else { ThemeSource::Preset(DEFAULT_PRESET.name) }
}

/// A regular file's text, at most `MAX_FILE` bytes (symlinks followed). A FIFO, a device or a
/// directory is an error (`InvalidInput`) without being opened, so nothing blocks.
pub fn read_capped(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    if !std::fs::metadata(path)?.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file"));
    }
    let mut text = String::new();
    std::fs::File::open(path)?.take(MAX_FILE).read_to_string(&mut text)?;
    Ok(text)
}

/// `dir/theme.toml`; absent → Default with no warning; unreadable → Default
/// with one. Without a `theme` key, `default_source` decides.
pub fn load_settings(dir: &Path) -> (ThemeSettings, Vec<String>) {
    load_settings_over(dir, &ThemeSaved::default())
}

/// `load_settings` with the settings file's saved keys on top of theme.toml, key by key.
pub fn load_settings_over(dir: &Path, saved: &ThemeSaved) -> (ThemeSettings, Vec<String>) {
    let source = default_source(dir);
    let (mut settings, mut warnings) = match read_capped(&dir.join(THEME_FILE)) {
        Ok(text) => parse_settings_or(&text, source),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (ThemeSettings { source, ..ThemeSettings::default() }, Vec::new()),
        Err(e) => (ThemeSettings { source, ..ThemeSettings::default() }, vec![format!("{THEME_FILE} unreadable: {e}")]),
    };
    saved.lay_over(&mut settings, &mut warnings);
    (settings, warnings)
}

#[cfg(test)]
mod tests;
