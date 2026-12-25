//! The theme keys of the settings, checked and listed with the value the theme in effect holds.
//! They are checked by theme.toml's own checks (`apply_key`, the same words). theme.toml is read when the listing is
//! asked for, as the launcher's file is, never on a period; the saved values lie over it as the
//! resolver lays them (`ThemeSaved::lay_over`).

use super::{file::inline, saved::Saved};
use alpheus_common::settings::keys::file::File;
use alpheus_common::settings::keys::{KEYS, Key};
use alpheus_common::theme::settings::source::ThemeSource;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_common::theme::settings::{apply_key, load_settings, load_settings_over};
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;
use std::path::Path;
use toml::Value;

/// `key`'s name in theme.toml and in the settings file's `[theme]` table.
fn name_of(key: &Key) -> &str {
    key.path.strip_prefix("theme.").unwrap_or(key.path)
}

/// The words of theme.toml's check when `value` for `key` would not pass; nothing to say when it
/// passes. The checks warn instead of refusing (a bad value falls back); here a warning refuses.
pub fn refusal(key: &Key, value: &Value) -> Option<String> {
    let mut warnings = Vec::new();
    apply_key(&mut ThemeSettings::default(), &mut warnings, name_of(key), value);
    (!warnings.is_empty()).then(|| warnings.join("; "))
}

/// The value of `key` in `s`, as the key's widget shows it.
fn value_of(s: &ThemeSettings, key: &Key) -> Option<Value> {
    Some(match name_of(key) {
        "theme" => Value::String(
            match &s.source {
                ThemeSource::Preset(name) => *name,
                ThemeSource::Wallpaper => "wallpaper",
            }
            .into(),
        ),
        "mode" => Value::String(s.mode.name().into()),
        "style" => Value::String(s.style.name().into()),
        "module_colors" => Value::String(s.module_colors.name().into()),
        // The slider steps by 0.05: two decimals, so 0.8 reads 0.8 and not 0.800000011920929.
        "opacity" => Value::Float((f64::from(s.opacity) * 100.0).round() / 100.0),
        _ => return None,
    })
}

/// One row per theme key: the value in effect, where it comes from, and what theme.toml says under
/// a saved value.
pub fn rows(saved: &Saved, config_dir: &Path) -> Vec<Row> {
    let (effective, _) = load_settings_over(config_dir, &saved.theme);
    let (file, _) = load_settings(config_dir);
    let default = ThemeSettings::default();
    KEYS.iter()
        .filter(|k| k.file == File::Theme)
        .filter_map(|key| {
            let saved = saved.get(key);
            // A saved value the checks refuse is stale: shown as saved, with their words.
            let stale = saved.and_then(|v| refusal(key, v));
            let shown = match (&stale, saved) {
                (Some(_), Some(v)) => v.clone(),
                _ => value_of(&effective, key)?,
            };
            let file_value = value_of(&file, key)?;
            let origin = match (&stale, saved) {
                (Some(_), _) => Origin::Stale,
                (None, Some(_)) => Origin::Saved,
                _ if value_of(&default, key) != Some(file_value.clone()) => Origin::File,
                _ => Origin::Default,
            };
            let value = inline(&shown);
            let note = stale.map(|words| words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect());
            Some(Row { key, origin, file_value: Some(inline(&file_value)).filter(|f| *f != value), value, note })
        })
        .collect()
}
