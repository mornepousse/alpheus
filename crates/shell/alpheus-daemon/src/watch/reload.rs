//! What a reload of the theme resolves and what it changes in the bar's shape.

use alpheus_bar::layout::placement::Placement;
use alpheus_common::files::read::read_bounded;
use alpheus_common::theme::mode::Mode;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::mode_setting::{ModeSetting, effective_mode};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::resolved::{Resolved, resolve_detailed, resolve_dir};
use alpheus_common::theme::settings::style::surface::Surface;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_common::theme::settings::{THEME_FILE, load_settings_over};
use std::fmt::Write as _;
use std::path::Path;

/// What a reload changes in the bar's shape.
#[derive(Debug, PartialEq)]
pub(crate) struct ShapeChange {
    /// The module colours, the style, or the opacity under `ghost` changed: re-lay out and repaint.
    pub(crate) repaint: bool,
    /// Between two placements (floating's or the plain one): every bar's layer surface is reconfigured before it paints again.
    pub(crate) placement: bool,
    /// What changed, for the reload's line: ", module colours full, style islands, opacity 0.6".
    pub(crate) note: String,
}

/// What a reload resolved.
pub(crate) struct Reload {
    pub(crate) settings: ThemeSettings,
    pub(crate) resolved: Resolved,
    /// theme.toml is empty and the settings in effect are not what an empty file means: kept.
    pub(crate) kept: bool,
}

/// The lines of `now` that `before` did not have: a reload repeats no warning.
pub(crate) fn fresh<'a>(before: &'a [String], now: &'a [String]) -> impl Iterator<Item = &'a String> + 'a {
    now.iter().filter(move |w| !before.contains(w))
}

/// A reload repaints when the roles changed or the bar's shape did (module colours, style, opacity):
/// the roles can be equal while the bar's look is not (see docs/features/themes.md).
pub(super) fn repaint_needed(new: &Roles, old: &Roles, shape_changed: bool) -> bool {
    shape_changed || new != old
}

pub(super) fn colours_name(mc: ModuleColors) -> &'static str {
    match mc {
        ModuleColors::None => "none",
        ModuleColors::Icons => "icons",
        ModuleColors::Full => "full",
        ModuleColors::Pills => "pills",
    }
}

/// Compares the settings in effect with the ones just read. Allocates only on a reload.
pub(crate) fn shape_change(old: &ThemeSettings, new: &ThemeSettings) -> ShapeChange {
    let mut note = String::new();
    if old.module_colors != new.module_colors {
        note.push_str(", module colours ");
        note.push_str(colours_name(new.module_colors));
    }
    if old.style != new.style {
        note.push_str(", style ");
        note.push_str(new.style.name());
    }
    // Only `ghost` reads the opacity: under any other style a new value changes no pixel.
    if new.style.parts().surface == Surface::Ghost && (old.opacity - new.opacity).abs() > f32::EPSILON {
        let _ = write!(note, ", opacity {}", new.opacity);
    }
    // Compared at a fixed height: only the shape of the placement matters here.
    let placement = Placement::for_style(old.style, 30) != Placement::for_style(new.style, 30);
    ShapeChange { repaint: !note.is_empty(), placement, note }
}

/// `resolve_dir` for a reload. When theme.toml exists but holds nothing (empty or whitespace) — an
/// editor truncating it mid-save, or left empty on purpose — the settings in effect (`previous`)
/// stay, so a floating bar never flips to flat and back; the colour files and the portal's word
/// still apply (a new wallpaper, a dark/light switch). Startup does not go through here: an empty
/// file there is the defaults.
pub(crate) fn reload_settings(dir: &Path, saved: &ThemeSaved, previous: &ThemeSettings, portal: impl FnOnce() -> Option<Mode>) -> Reload {
    let blank = matches!(read_bounded(&dir.join(THEME_FILE)), Ok(text) if text.bytes().all(|b| b.is_ascii_whitespace()));
    if !blank {
        let (settings, resolved) = resolve_dir(dir, saved, portal);
        return Reload { settings, resolved, kept: false };
    }
    // `portal` is asked only in mode auto, as `resolve_dir` does.
    // The saved values still land on top of what is in effect: one saved a moment ago applies.
    let mut settings = previous.clone();
    saved.lay_over(&mut settings, &mut Vec::new());
    let portal = if settings.mode == ModeSetting::Auto { portal() } else { None };
    let resolved = resolve_detailed(&settings, effective_mode(settings.mode, portal), dir);
    let kept = load_settings_over(dir, saved).0 != settings;
    Reload { settings, resolved, kept }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn a_reload_over_a_fifo_theme_toml_does_not_block() {
        let dir = TempPath::dir("reload-fifo");
        mkfifo(&dir.join(THEME_FILE));
        let path = dir.to_path_buf();
        let kept = promptly(move || reload_settings(&path, &ThemeSaved::default(), &ThemeSettings::default(), || None).kept);
        assert!(!kept);
    }

    /// Neither file is judged on a first part of it.
    #[test]
    fn a_reload_reads_no_config_file_in_part() {
        let dir = TempPath::dir("reload-whole");
        std::fs::write(dir.join(THEME_FILE), format!("{}theme = \"wallpaper\"\n", "\n".repeat(70 * 1024))).unwrap();
        std::fs::write(dir.join("colors.toml"), "#".repeat((1 << 20) + 1)).unwrap();
        let reload = reload_settings(&dir, &ThemeSaved::default(), &ThemeSettings::default(), || None);
        assert!(!reload.kept, "a theme.toml whose first 64 KiB are blank is not blank");
        let warnings = &reload.resolved.warnings;
        assert!(warnings.iter().any(|w| w.starts_with("colors.toml unreadable:")), "{warnings:?}");
    }
}
