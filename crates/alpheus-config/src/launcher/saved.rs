//! launcher.toml with the launcher keys the control center saved laid over it.
//!
//! The result is the very text `from_text` checks: the same checks, the same words, and a saved value that no longer passes is
//! dropped alone and reported by its key (the file's own errors keep their message and the defaults).
//! The saved values are held by the daemon (`SettingsApp.saved.launcher`): no settings file is read here.

use crate::bar::stale::Stale;
use crate::launcher::launcher_config::LauncherConfig;
use alpheus_common::settings::keys::KEYS;
use alpheus_common::settings::keys::file::File;
use std::path::Path;
use toml::{Table, Value};

/// The place of a launcher key in its table: `launcher.wallpaper.dir` is `wallpaper` then `dir`.
fn place(path: &str) -> Vec<&str> {
    path.strip_prefix("launcher.").unwrap_or(path).split('.').collect()
}

fn dig<'a>(mut table: &'a Table, place: &[&str]) -> Option<&'a Value> {
    let (last, parents) = place.split_last()?;
    for part in parents {
        table = table.get(*part)?.as_table()?;
    }
    table.get(*last)
}

/// `value` at `place` of `table`, the tables on the way made or merged into.
fn put(table: &mut Table, place: &[&str], value: Value) {
    let Some((last, parents)) = place.split_last() else { return };
    let mut table = table;
    for part in parents {
        let entry = table.entry(part.to_string()).or_insert_with(|| Value::Table(Table::new()));
        if !entry.is_table() {
            *entry = Value::Table(Table::new());
        }
        let Some(inner) = entry.as_table_mut() else { return };
        table = inner;
    }
    table.insert(last.to_string(), value);
}

impl LauncherConfig {
    /// launcher.toml, the saved launcher values over it: the configuration an open reads, the
    /// file's own warning (the saved values then lie over the defaults), and the saved values that
    /// did not pass, each alone.
    pub fn load_over(path: &Path, saved: &Table) -> (LauncherConfig, Option<String>, Vec<Stale>) {
        if saved.is_empty() {
            let (config, warning) = Self::load(path);
            return (config, warning, Vec::new());
        }
        let (mut base, warning) = file_table(path);
        let keys: Vec<(&'static str, Vec<&str>, &Value)> = KEYS
            .iter()
            .filter(|k| k.file == File::Launcher)
            .filter_map(|k| Some((k.path, place(k.path), dig(saved, &place(k.path))?)))
            .collect();
        // All at once first: the common case is one check.
        let mut all = base.clone();
        for (_, place, value) in &keys {
            put(&mut all, place, (*value).clone());
        }
        if let Ok(config) = Self::from_text(&all.to_string()) {
            return (config, warning, Vec::new());
        }
        let mut stale = Vec::new();
        for (key, place, value) in &keys {
            let mut next = base.clone();
            put(&mut next, place, (*value).clone());
            match Self::from_text(&next.to_string()) {
                Ok(_) => base = next,
                Err(words) => stale.push(Stale { key, words }),
            }
        }
        (Self::from_text(&base.to_string()).unwrap_or_default(), warning, stale)
    }
}

/// launcher.toml as a table, and the warning `load` would give; an absent, unreadable or invalid file
/// is an empty table (the defaults).
fn file_table(path: &Path) -> (Table, Option<String>) {
    match alpheus_common::files::read::read_bounded(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Table::new(), None),
        Err(e) => (Table::new(), Some(format!("launcher.toml unreadable: {}", alpheus_base::log::kind_word(e.kind())))),
        Ok(text) => match LauncherConfig::from_text(&text) {
            Ok(_) => (toml::from_str(&text).unwrap_or_default(), None),
            Err(m) => (Table::new(), Some(format!("launcher.toml invalid: {m}"))),
        },
    }
}

#[cfg(test)]
mod refused_file_tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn a_fifo_under_the_saved_settings_is_unreadable_and_does_not_block() {
        let dir = TempPath::dir("launcher-saved-fifo");
        let path = dir.join("launcher.toml");
        mkfifo(&path);
        let (_, message) = promptly(move || file_table(&path));
        assert_eq!(message.as_deref(), Some("launcher.toml unreadable: invalid"));
    }
}
