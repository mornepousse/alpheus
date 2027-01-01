//! `alpheus-saver` — theme-aware pixel-art Wayland screensaver.
//!
//! Ephemeral program: nothing stays resident when inactive. Covers every output with a
//! `Layer::Overlay` surface, renders deterministic procedural pixel-art scenes using alpheus's
//! shared theme resolver (`theme.toml` + saved settings + mode file), and exits cleanly on input
//! or signal.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod banner;
pub mod cli;
pub mod dismiss;
pub mod instance;
pub mod log;
pub mod render;
pub mod scenes;
pub mod wayland;

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use alpheus_common::paths;
use alpheus_common::theme::mode_file::{read_mode, runtime_from};
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::resolved::resolve_dir;

use banner::Banner;
use cli::{Action, USAGE, format_scene_list, parse};
use instance::Instance;
use render::palette::Palette;

pub const EXIT_OK: i32 = 0;
pub const EXIT_USAGE: i32 = 2;

/// Entry point for `alpheus-saver` given CLI arguments (without `argv[0]`).
pub fn run<I>(args: I) -> i32
where
    I: IntoIterator<Item = OsString>,
{
    let opts = match parse(args) {
        Ok(Action::Help) => {
            let _ = writeln!(std::io::stdout(), "{USAGE}");
            return EXIT_OK;
        }
        Ok(Action::List) => {
            let _ = write!(std::io::stdout(), "{}", format_scene_list());
            return EXIT_OK;
        }
        Ok(Action::Run(opts)) => opts,
        Err(msg) => {
            log::write(msg);
            return EXIT_USAGE;
        }
    };

    let _lock = match instance::claim(&instance::path(&paths::runtime_dir())) {
        Instance::Taken => {
            log::write("already running");
            return EXIT_OK;
        }
        Instance::Failed(why) => {
            log::write(why);
            None
        }
        Instance::Mine(file) => Some(file),
    };

    let config_dir = paths::config_dir();
    let roles = resolve_theme(&config_dir, &paths::state_dir(), runtime_from(|k| std::env::var_os(k)).as_deref());
    let palette = Palette::from_roles(&roles);
    let banner = opts.text.clone().unwrap_or_else(|| Banner::load_from_dir(&config_dir));
    wayland::run(opts, palette, banner)
}

/// Loads alpheus's active theme roles once at startup (no D-Bus, no watch).
fn resolve_theme(config_dir: &Path, state_dir: &Path, runtime: Option<&Path>) -> Roles {
    let saved = ThemeSaved::read(state_dir);
    let (_, resolved) = resolve_dir(config_dir, &saved, || Some(read_mode(runtime)));
    resolved.roles
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn resolves_saved_theme_over_file() {
        let cfg = TempPath::dir("saver-theme-cfg");
        let state = TempPath::dir("saver-theme-state");
        let empty = TempPath::dir("saver-theme-empty");
        std::fs::write(cfg.join("theme.toml"), "mode = \"dark\"\n").unwrap();
        std::fs::write(state.join("settings.toml"), "[theme]\nmode = \"light\"\n").unwrap();
        let light = resolve_theme(&cfg, &state, None);
        let dark = resolve_theme(&cfg, &empty, None);
        assert_ne!(light, dark);
    }
}
