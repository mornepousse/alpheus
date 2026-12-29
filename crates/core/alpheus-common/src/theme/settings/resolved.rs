//! `Resolved`, the settings and the colour files turned into `Roles`, with the lines its fallbacks say.

use super::mode_setting::{ModeSetting, effective_mode};
use super::source::ThemeSource;
use super::theme_settings::ThemeSettings;
use super::{DARK_FILE, LIGHT_FILE, load_settings_over};
use crate::files::read::read_bounded;
use crate::theme::color_file::parse_colors;
use crate::theme::mode::Mode;
use crate::theme::presets::{self, DEFAULT_PRESET, Preset};
use crate::theme::roles::Roles;
use crate::theme::saved::ThemeSaved;
use std::path::Path;

/// `resolve`'s result, plus whether a wallpaper colour file existed but was
/// unreadable or invalid (a hot reload keeps the
/// previous roles then; startup falls back to the default theme).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub roles: Roles,
    /// Something is wrong (an unusable file, an unknown theme, a settings line).
    pub warnings: Vec<String>,
    /// Informational: a documented fallback, no fault (no light file, no light variant).
    pub notes: Vec<String>,
    pub bad_file: bool,
}

/// The resolver's lines: `warnings` are errors (something is wrong), `notes` informational
/// (a documented fallback that is no fault: the TUI does not repeat them on every launch).
#[derive(Default)]
struct Lines {
    warnings: Vec<String>,
    notes: Vec<String>,
}

/// A colour file: read, absent, or unusable (with its line).
enum ColorFile {
    Found(Roles),
    Absent,
    Bad(String),
}

impl Resolved {
    /// Every line, errors first: what the daemon logs.
    pub fn lines(&self) -> Vec<String> {
        self.warnings.iter().chain(&self.notes).cloned().collect()
    }
}

/// `p`'s half for `mode`; a missing light half → its dark one, one note.
fn half(p: &Preset, mode: Mode, w: &mut Lines) -> Roles {
    match (mode, p.light) {
        (Mode::Dark, _) => p.dark,
        (Mode::Light, Some(light)) => light,
        (Mode::Light, None) => {
            w.notes.push(format!("theme {:?} has no light variant: using its dark one", p.name));
            p.dark
        }
    }
}

fn read_colors(dir: &Path, file: &str, mode: Mode) -> ColorFile {
    match read_bounded(&dir.join(file)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ColorFile::Absent,
        Err(e) => ColorFile::Bad(format!("{file} unreadable: {e}")),
        Ok(text) => match parse_colors(&text, mode) {
            Ok(roles) => ColorFile::Found(roles),
            Err(e) => ColorFile::Bad(format!("invalid {file}: {e}")),
        },
    }
}

/// theme = "wallpaper": the light file in light mode, else the
/// dark file (read as dark, since that is what it is); any unusable file →
/// the default theme, and `bad` set (an absent file leaves it alone).
fn wallpaper(mode: Mode, dir: &Path, w: &mut Lines, bad: &mut bool) -> Roles {
    let fallback = DEFAULT_PRESET.name;
    if mode == Mode::Light {
        match read_colors(dir, LIGHT_FILE, Mode::Light) {
            ColorFile::Found(roles) => return roles,
            ColorFile::Absent => w.notes.push(format!("{LIGHT_FILE} not found: light mode uses {DARK_FILE}")),
            ColorFile::Bad(line) => {
                *bad = true;
                w.warnings.push(format!("{line}, using {fallback:?}"));
                return half(DEFAULT_PRESET, mode, w);
            }
        }
    }
    match read_colors(dir, DARK_FILE, Mode::Dark) {
        ColorFile::Found(roles) => roles,
        ColorFile::Absent => {
            w.warnings.push(format!("theme \"wallpaper\": {DARK_FILE} not found, using {fallback:?}"));
            half(DEFAULT_PRESET, mode, w)
        }
        ColorFile::Bad(line) => {
            *bad = true;
            w.warnings.push(format!("{line}, using {fallback:?}"));
            half(DEFAULT_PRESET, mode, w)
        }
    }
}

/// The roles for `settings` in `mode`. Reads `dir/colors.toml` /
/// `dir/colors-light.toml` for Wallpaper only; falls back one line at a time;
/// overrides apply last. Each failure is one warning line.
pub fn resolve(settings: &ThemeSettings, mode: Mode, dir: &Path) -> (Roles, Vec<String>) {
    let r = resolve_detailed(settings, mode, dir);
    let lines = r.lines();
    (r.roles, lines)
}

/// `resolve`, with `bad_file` and the lines split into errors and notes.
pub fn resolve_detailed(settings: &ThemeSettings, mode: Mode, dir: &Path) -> Resolved {
    let mut w = Lines::default();
    let mut bad_file = false;
    let mut roles = match &settings.source {
        ThemeSource::Wallpaper => wallpaper(mode, dir, &mut w, &mut bad_file),
        ThemeSource::Preset(name) => {
            if let Some(p) = presets::preset(name) {
                half(p, mode, &mut w)
            } else {
                w.warnings.push(format!("unknown theme {name:?}, using {:?}", DEFAULT_PRESET.name));
                half(DEFAULT_PRESET, mode, &mut w)
            }
        }
    };
    settings.overrides.apply(&mut roles);
    Resolved { roles, warnings: w.warnings, notes: w.notes, bad_file }
}

/// The one way to the theme in effect, at startup and on every reload: theme.toml (`load_settings`,
/// whose lines come first among the warnings) with the settings file's saved keys over it, the mode (`portal`: the portal's word, asked in mode auto only),
/// the colour files.
pub fn resolve_dir(dir: &Path, saved: &ThemeSaved, portal: impl FnOnce() -> Option<Mode>) -> (ThemeSettings, Resolved) {
    let (settings, mut warnings) = load_settings_over(dir, saved);
    // `portal` is asked only in mode auto (the TUI reads a file there).
    let portal = if settings.mode == ModeSetting::Auto { portal() } else { None };
    let mut resolved = resolve_detailed(&settings, effective_mode(settings.mode, portal), dir);
    warnings.append(&mut resolved.warnings);
    resolved.warnings = warnings;
    (settings, resolved)
}
