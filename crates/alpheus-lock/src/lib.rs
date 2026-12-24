//! alpheus-lock — the lock screen (docs/features/lock.md). A short-lived
//! process started by hypridle's `lock_cmd`: it locks the session through ext-session-lock-v1, asks a
//! forked authentication child (PAM) to check the password, and unlocks in one place only, after
//! that child answers OK. Every other way out (a panic, an error, a signal, the compositor going)
//! leaves the session locked.

pub mod auth;
#[cfg(any(test, feature = "fake-auth"))]
pub mod fake;
pub mod log;
pub mod password;
pub mod process;
pub mod screen;
pub mod session;

use alpheus_common::paths;
use process::harden;
use process::instance::{self, Instance};
use screen::date;

pub use alpheus_common::process::harden::Hardening;

/// The whole locker; returns the process's exit code. `make` builds the
/// authenticator inside each authentication child (`pam::Pam` in the locker, `fake::Fake` in the
/// test binary).
pub fn run<A: auth::authenticator::Authenticator, F: Fn() -> Option<A>>(hardening: Hardening, make: F) -> i32 {
    // Stdio first: a closed slot would take the lock file or a child's socket, which a child keeps.
    if !auth::child::stdio_open() {
        log::write("stdio: /dev/null could not be opened");
    }
    // Before anything else.
    for line in harden::harden(hardening) {
        log::write(&format!("hardening: {line}"));
    }
    if std::env::args_os().len() > 1 {
        log::write("arguments ignored: alpheus-lock takes none");
    }
    let _instance = match instance::claim(&instance::path(&paths::runtime_dir())) {
        Instance::Taken => {
            log::write("another alpheus-lock holds the lock: the session is already locked");
            return 0;
        }
        Instance::Failed(why) => {
            log::write(&format!("{why}; locking anyway"));
            None
        }
        Instance::Mine(file) => Some(file),
    };
    // Before any thread or Wayland connection: only processes so far.
    let (children, warnings) = auth::child::children::Children::fork(&make, &hardening, auth::child::children::CHILDREN);
    for w in &warnings {
        log::write(w);
    }
    #[cfg(any(test, feature = "fake-auth"))]
    let children = match fake::deadline() {
        Some(limit) => children.with_deadline(limit),
        None => children,
    };
    log::write(&format!("authentication children: {}", children.describe()));
    let config_dir = paths::config_dir();
    let roles = theme(&config_dir);
    // cosmic-text shapes with a rayon pool: one thread is enough (the bar's rule, launch.rs).
    // SAFETY: no thread exists yet in this process; the children are separate processes.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    let (painter, warnings) = screen::painter::Painter::new(roles, &font(&config_dir));
    for w in &warnings {
        log::write(w);
    }
    session::app::run(children, painter, date::locale_names())
}

/// bar.toml's `[font]` (the lock draws with the bar's font), as the cards read it.
fn font(config_dir: &std::path::Path) -> alpheus_common::config::font::FontConfig {
    alpheus_common::config::font::font_config(config_dir)
}

/// The theme, once: theme.toml, presets, wallpaper colours; in mode `auto` the mode the
/// daemon publishes, like the TUI (no D-Bus here). Each warning is one line.
fn theme(config_dir: &std::path::Path) -> alpheus_common::theme::roles::Roles {
    let runtime = alpheus_common::theme::mode_file::runtime_from(|k| std::env::var_os(k));
    theme_in(config_dir, &paths::state_dir(), runtime.as_deref())
}

/// `theme` with the state directory (the settings file's saved theme keys, laid over theme.toml)
/// and the runtime directory (the daemon's mode file) given.
fn theme_in(
    config_dir: &std::path::Path,
    state_dir: &std::path::Path,
    runtime: Option<&std::path::Path>,
) -> alpheus_common::theme::roles::Roles {
    use alpheus_common::theme::mode_file::read_mode;
    let saved = alpheus_common::theme::saved::ThemeSaved::read(state_dir);
    let (_, resolved) = alpheus_common::theme::settings::resolved::resolve_dir(config_dir, &saved, || Some(read_mode(runtime)));
    for line in resolved.lines() {
        log::write(&line);
    }
    resolved.roles
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn the_lock_passes_the_saved_theme() {
        let config = TempPath::dir("lock-theme-config");
        let state = TempPath::dir("lock-theme-state");
        let none = TempPath::dir("lock-theme-none");
        std::fs::write(state.join("settings.toml"), "[theme]\nmode = \"light\"\n").unwrap();
        std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
        let saved = theme_in(&config, &state, None);
        std::fs::write(config.join("theme.toml"), "mode = \"light\"\n").unwrap();
        let light = theme_in(&config, &none, None);
        std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
        let dark = theme_in(&config, &none, None);
        assert_ne!(light, dark);
        assert_eq!(saved, light, "the saved mode wins over theme.toml's");
    }

    /// The lock draws with bar.toml's `[font]` and asks nothing else of the file: a key it does not
    /// know in another table neither resets the font nor says anything.
    #[test]
    #[expect(clippy::float_cmp, reason = "the size is the literal read or the default constant, stored unchanged")]
    fn the_lock_reads_only_the_font_table_of_bar_toml() {
        let config = TempPath::dir("lock-font");
        std::fs::write(config.join("bar.toml"), "[bar]\nbogus_key = 1\n\n[font]\nsize = 18\n").unwrap();
        assert_eq!(font(&config).size, 18.0);
    }

    /// A font the bar would refuse never reaches the painter: a zero size makes cosmic-text assert
    /// once the session is locked, and a huge one allocates without end.
    #[test]
    #[expect(clippy::float_cmp, reason = "the size is the literal read or the default constant, stored unchanged")]
    fn a_font_the_bar_would_refuse_is_the_default() {
        let default = alpheus_common::config::font::FontConfig::default();
        for bad in ["size = 0", "size = inf", "size = nan", "size = 1e9", "size = 5.9", "size = 48.1", "family = \"  \""] {
            let config = TempPath::dir("lock-font-bad");
            std::fs::write(config.join("bar.toml"), format!("[font]\n{bad}\n")).unwrap();
            assert_eq!(font(&config), default, "{bad}");
        }
        let config = TempPath::dir("lock-font-edge");
        std::fs::write(config.join("bar.toml"), "[font]\nsize = 48\n").unwrap();
        assert_eq!(font(&config).size, 48.0, "the bar's own bounds are kept");
    }
}
