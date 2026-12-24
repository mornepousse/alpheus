//! The settings the control center saves:
//! the file `$XDG_STATE_HOME/alpheus/settings.toml`, which only this daemon reads and writes
//! (`file`), the values held in memory with where each came from (`SettingsApp`), their laying over
//! `bar.toml` at start one key at a time (`overlay`), and one function per page that applies a
//! change to what is running (`apply`).
//!
//! Never:
//! - accept a key that is not in `alpheus_common::settings::keys::KEYS`: a hand-edited file cannot
//!   reach a command, a hook or a binding (`parse` ignores it and names it);
//! - read the file again after the start, or read the user's `bar.toml` again on a change: the
//!   configuration in effect and the one `bar.toml` gave at this start (`base`) are held;
//! - let one saved value that no longer passes the checks drop the others, or leave the file: it
//!   is `stale`, logged once by key name, and stays saved;
//! - log a value, a path, an app or a font name: a key name and a count only (`guardrails_settings.rs`);
//! - write the file anywhere but through `state_file`.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (the Settings tab).

use alpheus_common::settings::keys::Key;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_config::bar::{bar_config::BarConfig, keys::get_key};
use std::path::{Path, PathBuf};

pub mod app;
pub mod apply;
pub mod clock_tick;
#[cfg(test)]
mod tests;

use alpheus_config::bar::stale::Stale;
use alpheus_settings::settings::file::{ReadFile, read};
use alpheus_settings::settings::overlay::overlay;
use alpheus_settings::settings::saved::Saved;
use alpheus_settings::settings::{class, file, launcher, theme};
pub(crate) use app::request as settings_request;

/// How a change reached what is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// In effect now.
    Now,
    /// Saved; nothing running reads it before the next start.
    AtNextStart,
    /// The change starts or stops a source: the daemon restarts after a confirmation, for this reason.
    Restart(&'static str),
}

/// The one line a failed write says: the kind of the error, never the path.
pub(super) fn not_saved(kind: std::io::ErrorKind) {
    alpheus_base::log::write(&format!("settings: not saved ({kind:?})"));
}

/// The bar's fonts were rebuilt with another family than the one asked for: the family is not named.
pub(super) fn font_replaced() {
    alpheus_base::log::write("settings: font replaced");
}

/// The bar's fonts could not be rebuilt: the old ones stay.
pub(super) fn fonts_not_rebuilt() {
    alpheus_base::log::write("settings: fonts not rebuilt");
}

/// The loop refused a new clock period: the clock keeps its old one.
pub(super) fn clock_kept() {
    alpheus_base::log::write("settings: clock period kept");
}

/// What the daemon holds of the saved settings (the `App`'s one field for them).
#[derive(Debug, Default)]
pub struct SettingsApp {
    /// The values the control center saved, as the file holds them.
    pub saved: Saved,
    /// The configuration `bar.toml` gave at this start, before the saved values: where a row's file
    /// value and a Reset come from. Held only once something is saved (None: it is the one in effect).
    pub base: Option<Box<BarConfig>>,
    /// The saved values that no longer pass the checks, dropped alone and kept in the file.
    pub stale: Vec<Stale>,
    /// A change started or stopped a source: the loop ends and the daemon starts again.
    pub restart: bool,
    /// The state directory the file is written in.
    pub dir: PathBuf,
    /// Where launcher.toml is: a launcher key is checked against it, and listed with its value.
    pub config_dir: PathBuf,
    /// The clock's source and the period it was armed for (a seconds format re-arms it).
    pub clock: clock_tick::ClockTick,
    /// The `[resources]` the reader on the loop has to follow: set by a change of `show` or
    /// `disk_mounts`, taken by the reader's next tick (the same timer, never a second one).
    pub reader: Option<alpheus_config::modules::resources::ResourcesConfig>,
}

impl SettingsApp {
    /// The saved settings of `state_dir` laid over `config`, logged as the daemon logs.
    pub fn at_start(config: BarConfig, state_dir: &Path) -> (SettingsApp, BarConfig) {
        let (mut app, config) = SettingsApp::at_start_with(config, state_dir, &mut alpheus_base::log::write);
        app.config_dir = alpheus_common::paths::config_dir();
        (app, config)
    }

    /// `at_start`, the log lines handed to `say`: a count, a key name, nothing else.
    pub fn at_start_with(config: BarConfig, state_dir: &Path, say: &mut dyn FnMut(&str)) -> (SettingsApp, BarConfig) {
        let (mut app, config) = SettingsApp::read_at_start(config, state_dir, say);
        app.dir = state_dir.to_path_buf();
        (app, config)
    }

    fn read_at_start(config: BarConfig, state_dir: &Path, say: &mut dyn FnMut(&str)) -> (SettingsApp, BarConfig) {
        let (saved, unknown) = match read(state_dir) {
            ReadFile::Absent => return (SettingsApp::default(), config),
            ReadFile::NotOurs => {
                say("settings: file not ours");
                return (SettingsApp::default(), config);
            }
            ReadFile::TooLarge => {
                say("settings: file too large");
                return (SettingsApp::default(), config);
            }
            ReadFile::Invalid => {
                say("settings: file not read");
                return (SettingsApp::default(), config);
            }
            ReadFile::Read(saved, unknown) => (saved, unknown),
        };
        // A count: the names are the file's own words, not the table's.
        if !unknown.is_empty() {
            say(&format!("settings: {} unknown keys ignored", unknown.len()));
        }
        if saved.is_empty() {
            return (SettingsApp::default(), config);
        }
        let (effective, stale) = overlay(&config, &saved);
        for s in &stale {
            say(&format!("settings: a saved setting was not applied: {}", s.key));
        }
        let n = saved.len() - stale.len();
        if n > 0 {
            say(&format!("settings: {n} saved settings in use"));
        }
        (
            SettingsApp {
                saved,
                base: Some(Box::new(config)),
                stale,
                restart: false,
                dir: PathBuf::new(),
                config_dir: PathBuf::new(),
                clock: Default::default(),
                reader: None,
            },
            effective,
        )
    }

    /// Where `key`'s value in `effective` comes from. The launcher's and the theme's keys are read
    /// by their own readers, which tag them (a bar key only here; the others read as the default).
    pub fn origin(&self, key: &Key, effective: &BarConfig) -> Origin {
        if self.stale.iter().any(|s| s.key == key.path) {
            return Origin::Stale;
        }
        if self.saved.get(key).is_some() {
            return Origin::Saved;
        }
        match (self.file_value(key, effective), get_key(&BarConfig::default(), key.path)) {
            (Some(file), Some(default)) if file != default => Origin::File,
            _ => Origin::Default,
        }
    }

    /// What `bar.toml` says for `key` at this start (the one `base` holds once something is saved,
    /// else the configuration in effect): the value a Reset goes back to. None for a key that is
    /// not a bar key.
    pub fn file_value(&self, key: &Key, effective: &BarConfig) -> Option<toml::Value> {
        get_key(self.base.as_deref().unwrap_or(effective), key.path)
    }
}
