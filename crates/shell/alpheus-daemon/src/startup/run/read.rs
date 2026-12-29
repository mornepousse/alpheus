//! What `run` reads at start-up: the saved settings over bar.toml, launcher.toml's wallpaper, the theme.

use super::{Loaded, settings};
use alpheus_base::log::write as log;
use alpheus_common::paths;
use alpheus_common::theme::mode::Mode as Scheme;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::mode_setting::{ModeSetting, effective_mode};
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_common::theme::settings::source::ThemeSource;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_config::wallpaper::WallpaperConfig;
use std::path::Path;

/// The `[wallpaper]` the start uses: launcher.toml's, with the saved launcher values over it when
/// there are any (the file's own warning was said by `settings`; a saved value that does not pass is
/// named by its key).
fn wallpaper_over_saved(directory: &Path, settings: &crate::features::settings::SettingsApp, plain: WallpaperConfig) -> WallpaperConfig {
    if settings.saved.launcher.is_empty() {
        return plain;
    }
    let path = alpheus_config::launcher::launcher_config::config_path(directory);
    let (launcher, _, stale) = alpheus_config::launcher::launcher_config::LauncherConfig::load_over(&path, &settings.saved.launcher);
    for s in &stale {
        log(&format!("settings: a saved setting was not applied: {}", s.key));
    }
    launcher.wallpaper
}

/// The theme: theme.toml, the mode in effect (`portal`: the portal's word in mode
/// auto, None before it answers or without one) and the colour files, through the shared resolver.
/// Startup and every reload (`App::theme_changed`) go through `resolve_dir`. Warnings: one line each.
pub(super) fn theme(directory: &Path, saved: &ThemeSaved, portal: Option<Scheme>) -> (ThemeSettings, Roles, Vec<String>) {
    let (settings, resolved) = resolve_dir(directory, saved, || portal);
    let lines = resolved.lines();
    (settings, resolved.roles, lines)
}

/// "catppuccin, dark", "wallpaper, light (auto)": the theme in effect, for the log.
pub fn describe(settings: &ThemeSettings, mode: Scheme) -> String {
    let source = match &settings.source {
        ThemeSource::Preset(name) => *name,
        ThemeSource::Wallpaper => "wallpaper",
    };
    let mode = match mode {
        Scheme::Dark => "dark",
        Scheme::Light => "light",
    };
    let auto = if settings.mode == ModeSetting::Auto { " (auto)" } else { "" };
    format!("{source}, {mode}{auto}")
}

/// Reads bar.toml, the saved settings over it, and the theme (warnings logged, the theme line too).
pub(super) fn load_settings() -> Loaded {
    let config_dir = paths::config_dir();
    let (config, warnings, wallpaper, bar_warning) = settings(&config_dir);
    for a in &warnings {
        log(a);
    }
    let (settings, config) = crate::features::settings::SettingsApp::at_start(config, &paths::state_dir());
    let wallpaper = wallpaper_over_saved(&config_dir, &settings, wallpaper);
    // No portal yet (the portal is followed once the loop runs): mode auto starts dark.
    let (theme_settings, roles, theme_warnings) = theme(&config_dir, &settings.saved.theme, None);
    for a in &theme_warnings {
        log(a);
    }
    log(&format!("theme: {}", describe(&theme_settings, effective_mode(theme_settings.mode, None))));
    Loaded { config, theme_settings, roles, theme_warnings, wallpaper, settings, bar_warning }
}
