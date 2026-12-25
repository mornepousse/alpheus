//! The launcher keys of the settings, checked and listed with the value an open would read.
//! They are checked by the launcher's own checks against launcher.toml. launcher.toml is read when a launcher key is
//! checked or the listing is asked for, as an open reads it, never on a period.

use super::{file::inline, saved::Saved};
use alpheus_common::settings::keys::file::File;
use alpheus_common::settings::keys::{KEYS, Key};
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;
use alpheus_config::launcher::{
    launcher_config::{LauncherConfig, config_path},
    skin_tone::SkinTone,
};
use std::path::Path;
use toml::Value;

/// The words of the launcher's check when `value` for `key` would not pass over what is saved and
/// the launcher.toml of `config_dir`; nothing to say when it passes.
pub fn refusal(saved: &Saved, config_dir: &Path, key: &'static Key, value: &Value) -> Option<String> {
    let mut trial = saved.clone();
    trial.set(key, value.clone());
    let (_, _, stale) = LauncherConfig::load_over(&config_path(config_dir), &trial.launcher);
    stale.into_iter().find(|x| x.key == key.path).map(|x| x.words)
}

/// The value of `path` in `c`, as the key's widget shows it.
fn value_of(c: &LauncherConfig, path: &str) -> Option<Value> {
    let number = |n: usize| Value::Integer(i64::try_from(n).unwrap_or(i64::MAX));
    Some(match path {
        "launcher.rows" => number(usize::from(c.rows)),
        "launcher.search" => Value::String(c.search.clone()),
        "launcher.history" => number(c.history),
        "launcher.query_history" => number(c.files.query_history),
        "launcher.recent_files" => number(c.files.recent_files),
        "launcher.skin_tone" => Value::String(skin_tone_word(c.skin_tone).into()),
        "launcher.wallpaper.dir" => Value::String(c.wallpaper.dir.clone()),
        "launcher.wallpaper.remember" => Value::Boolean(c.wallpaper.remember),
        _ => return None,
    })
}

fn skin_tone_word(t: SkinTone) -> &'static str {
    match t {
        SkinTone::None => "none",
        SkinTone::Light => "light",
        SkinTone::MediumLight => "medium-light",
        SkinTone::Medium => "medium",
        SkinTone::MediumDark => "medium-dark",
        SkinTone::Dark => "dark",
    }
}

/// One row per launcher key: what an open would read, where it comes from, and what launcher.toml
/// says under a saved value.
pub fn rows(saved: &Saved, config_dir: &Path) -> Vec<Row> {
    let path = config_path(config_dir);
    let (effective, _, stale) = LauncherConfig::load_over(&path, &saved.launcher);
    let (file, _) = LauncherConfig::load(&path);
    let default = LauncherConfig::default();
    KEYS.iter()
        .filter(|k| k.file == File::Launcher)
        .filter_map(|key| {
            let stale = stale.iter().find(|x| x.key == key.path);
            let saved = saved.get(key);
            let shown = match (stale, saved) {
                (Some(_), Some(v)) => v.clone(),
                _ => value_of(&effective, key.path)?,
            };
            let file_value = value_of(&file, key.path)?;
            let origin = match (stale, saved) {
                (Some(_), _) => Origin::Stale,
                (None, Some(_)) => Origin::Saved,
                _ if value_of(&default, key.path) != Some(file_value.clone()) => Origin::File,
                _ => Origin::Default,
            };
            let value = inline(&shown);
            let note = stale.map(|x| x.words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect());
            Some(Row { key, origin, file_value: Some(inline(&file_value)).filter(|f| *f != value), value, note })
        })
        .collect()
}
