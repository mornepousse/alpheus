//! The control center resolves its colours through the one resolver, the settings file's saved
//! theme keys over theme.toml.

use alpheus_center::app::center::run::build_app_in;
use alpheus_center::look::theme::Theme;
use alpheus_center::state::tab::Tab;
use alpheus_common::temp_path::TempPath;
use std::time::Instant;

#[test]
fn the_center_passes_the_saved_theme() {
    let config = TempPath::dir("center-saved-config");
    let state = TempPath::dir("center-saved-state");
    let none = TempPath::dir("center-saved-none");
    std::fs::write(state.join("settings.toml"), "[theme]\nmode = \"light\"\n").unwrap();
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let app = build_app_in(&config, &state, Tab::Home, Instant::now());
    let plain = build_app_in(&config, &none, Tab::Home, Instant::now());
    std::fs::write(config.join("theme.toml"), "mode = \"light\"\n").unwrap();
    let light = build_app_in(&config, &none, Tab::Home, Instant::now());
    let _: &Theme = &app.theme;
    assert_ne!(plain.theme, light.theme);
    assert_eq!(app.theme, light.theme, "the saved mode wins over theme.toml's");
}
