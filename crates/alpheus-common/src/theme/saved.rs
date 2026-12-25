//! The theme keys saved in the settings file, read-only, laid over theme.toml.
//!
//! The file is `$XDG_STATE_HOME/alpheus/settings.toml`, its
//! `[theme]` table, laid over theme.toml by the one resolver so every reader (the daemon, the
//! control center, the cards, the lock) sees the same theme. The daemon alone writes the file; this
//! reader is read-only, takes the `[theme]` table and nothing else, and never follows a link.
//!
//! Never:
//! - write the settings file from here (the daemon owns it, through `state_file`);
//! - read more than `READ_CAP` bytes, or open a link, a FIFO or someone else's file;
//! - apply a saved value that theme.toml's checks refuse: it is dropped, with their words.

use super::settings::apply_key;
use super::settings::theme_settings::ThemeSettings;
use crate::settings::keys::KEYS;
use crate::settings::keys::file::File;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// The settings file's name in the state directory.
const FILE: &str = "settings.toml";

/// Bytes read; more is not our file. The daemon's own cap.
const READ_CAP: u64 = 16 * 1024;

/// The saved `[theme]` keys as TOML values, in the settings file's own spelling (`mode`, `theme`,
/// `style`, `module_colors`, `opacity`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeSaved(toml::Table);

/// The theme keys of the settings table, without their `theme.` prefix.
fn settable(name: &str) -> bool {
    KEYS.iter().any(|k| k.file == File::Theme && k.path.strip_prefix("theme.") == Some(name))
}

impl ThemeSaved {
    /// What `state_dir/settings.toml` saves for the theme. Absent, a link, a FIFO or other special
    /// file, someone else's, over 16 KiB or not TOML: nothing.
    pub fn read(state_dir: &Path) -> ThemeSaved {
        let path = state_dir.join(FILE);
        // SAFETY: geteuid(2) cannot fail.
        let me = unsafe { libc::geteuid() };
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_file() && m.uid() == me => {}
            _ => return ThemeSaved::default(),
        }
        let mut bytes = Vec::new();
        let read = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .and_then(|f| f.take(READ_CAP + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > READ_CAP {
            return ThemeSaved::default();
        }
        let Some(doc) = String::from_utf8(bytes).ok().and_then(|t| toml::from_str::<toml::Table>(&t).ok()) else {
            return ThemeSaved::default();
        };
        match doc.get("theme") {
            Some(toml::Value::Table(t)) => ThemeSaved::from_table(t.clone()),
            _ => ThemeSaved::default(),
        }
    }

    /// The settable keys of `t`; the others are dropped.
    pub fn from_table(mut t: toml::Table) -> ThemeSaved {
        t.retain(|k, _| settable(k));
        ThemeSaved(t)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&toml::Value> {
        self.0.get(key)
    }

    /// The table, for the daemon's file.
    pub fn table(&self) -> &toml::Table {
        &self.0
    }

    pub fn table_mut(&mut self) -> &mut toml::Table {
        &mut self.0
    }

    /// The saved keys laid over `s`, in the table's order, each checked as theme.toml checks it: a
    /// refused value is dropped with theme.toml's words (in `w`) and leaves what was under it.
    pub fn lay_over(&self, s: &mut ThemeSettings, w: &mut Vec<String>) {
        for key in KEYS.iter().filter(|k| k.file == File::Theme) {
            let name = key.path.strip_prefix("theme.").unwrap_or(key.path);
            let Some(value) = self.0.get(name) else { continue };
            let (mut next, mut words) = (s.clone(), Vec::new());
            apply_key(&mut next, &mut words, name, value);
            if words.is_empty() {
                *s = next;
            } else {
                w.append(&mut words);
            }
        }
    }
}
