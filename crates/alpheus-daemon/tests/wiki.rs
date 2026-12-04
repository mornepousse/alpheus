//! The configuration wiki (`docs/wiki/`): every example loads with the loader of its file.

use alpheus_common::config::Config;
use alpheus_common::theme::settings::parse_settings;
use alpheus_daemon::config::BarConfig;
use alpheus_daemon::launcher::config::LauncherConfig;
use std::path::{Path, PathBuf};

const KINDS: [&str; 4] = ["bar", "launcher", "theme", "config"];

fn wiki_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/wiki")
}

/// `"minimal-bar.bar.toml"` → `"bar"`.
fn second_extension(name: &str) -> &str {
    let stem = name.strip_suffix(".toml").unwrap_or(name);
    stem.rsplit_once('.').map_or("", |(_, ext)| ext)
}

/// Every file of `examples/`, sorted by name; anything but a regular `*.<kind>.toml` is a panic, so
/// that a stray file is never silently skipped.
fn examples() -> Vec<(String, String)> {
    let dir = wiki_dir().join("examples");
    let mut list = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().unwrap();
        assert!(kind.is_file(), "examples/{name}: not a regular file");
        assert!(
            name.ends_with(".toml") && KINDS.contains(&second_extension(&name)),
            "examples/{name}: expected <recipe>-<variant>.<bar|launcher|theme|config>.toml"
        );
        list.push((name, std::fs::read_to_string(entry.path()).unwrap()));
    }
    list.sort();
    list
}

/// The warnings the loader of `kind` gives for the file at `path`.
fn warnings_of(kind: &str, path: &Path) -> Result<Vec<String>, String> {
    match kind {
        "bar" => Ok(BarConfig::load(path).1.into_iter().collect()),
        "launcher" => {
            let mut w: Vec<String> = LauncherConfig::load(path).1.into_iter().collect();
            if w.is_empty() {
                // `load` hides the notes of a file it trims: read them from the text.
                let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                if let Ok(c) = LauncherConfig::from_text(&text) {
                    w.extend(c.notes);
                }
            }
            Ok(w)
        }
        "theme" => {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(parse_settings(&text).1)
        }
        "config" => Ok(Config::load(path).1.into_iter().collect()),
        other => Err(format!("unknown configuration file kind `{other}`")),
    }
}

#[test]
fn every_example_loads_without_a_warning() {
    let list = examples();
    assert!(!list.is_empty(), "docs/wiki/examples/ holds no example");
    for (name, _) in &list {
        let kind = second_extension(name);
        let w = warnings_of(kind, &wiki_dir().join("examples").join(name)).unwrap();
        assert!(w.is_empty(), "{name}: {w:?}");
    }
}

#[test]
fn an_unknown_second_extension_is_refused() {
    assert!(warnings_of("displays", Path::new("x")).is_err());
    assert!(warnings_of("toml", Path::new("x")).is_err());
}
