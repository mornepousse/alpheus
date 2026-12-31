//! A command read from a file is an `Argv`, checked where it is read (docs/decisions.md, "A command
//! from a file is an Argv, checked where it is read"). A list of words in a config struct is
//! therefore one of the lists below, which are not commands; a new one is either a command (make it
//! an `Argv` or `Option<Argv>`) or a list of names, added here with what it holds.

use std::fs;
use std::path::{Path, PathBuf};

/// `file:field` of every list of words that is not a command, and what it holds.
const NOT_COMMANDS: &[(&str, &str)] = &[
    ("alpheus-config/src/modules/privacy_config.rs:ignore", "program names"),
    ("alpheus-config/src/modules/media_config.rs:ignore", "player names"),
    ("alpheus-config/src/modules/clock_config.rs:zones", "IANA zone names, an optional label"),
    ("alpheus-config/src/modules/clock_config.rs:calendars", ".ics file or folder paths, read only"),
    ("alpheus-config/src/commands/shield_auto.rs:trusted_wifi", "network names"),
    ("alpheus-config/src/launcher/launcher_config.rs:notes", "note tab names"),
    ("alpheus-config/src/bar/bar_config.rs:notes", "note tab names"),
    ("alpheus-config/src/tools/tools_config.rs:hide", "entry names"),
    ("alpheus-config/src/tools/tools_config.rs:root", "entry names"),
    ("alpheus-config/src/tools/tools_config.rs:binds_files", "file paths"),
    ("alpheus-config/src/tools/entry_config.rs:choices", "choice labels"),
    ("alpheus-common/src/config/font.rs:fallback", "font families"),
    // A command, read through the Argv words visitor field by field so that a bad check drops alone.
    ("alpheus-center/src/config/check.rs:run", "a check's command, checked by its reader"),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                rust_files(&path, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// The folder of the crate `name`: directly in `crates/`, or in one of its group folders.
fn crate_dir(crates: &Path, name: &str) -> PathBuf {
    let direct = crates.join(name);
    if direct.is_dir() {
        return direct;
    }
    let mut grouped = fs::read_dir(crates).unwrap().flatten().map(|group| group.path().join(name));
    grouped.find(|p| p.is_dir()).unwrap_or_else(|| panic!("no crate named {name}"))
}

/// The `file:field` of each `field: Vec<String>` or `field: Option<Vec<String>>` under `dirs`.
fn word_lists(crates: &Path, dirs: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    for dir in dirs {
        // `<crate>/<path>`, named as such wherever the crate's group folder is.
        let (krate, below) = dir.split_once('/').expect("<crate>/<path>");
        let folder = crate_dir(crates, krate);
        let mut inside = Vec::new();
        rust_files(&folder.join(below), &mut inside);
        files.extend(inside.into_iter().map(|f| (format!("{krate}/{}", f.strip_prefix(&folder).unwrap().to_string_lossy()), f)));
    }
    let mut found = Vec::new();
    for (rel, file) in files {
        for line in fs::read_to_string(&file).unwrap().lines() {
            let line = line.trim_start().trim_start_matches("pub(crate) ").trim_start_matches("pub ");
            let Some((field, ty)) = line.split_once(": ") else { continue };
            let ty = ty.trim_end_matches(',');
            let is_field = !field.is_empty() && field.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if is_field && (ty == "Vec<String>" || ty == "Option<Vec<String>>") {
                found.push(format!("{rel}:{field}"));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_list_of_words_in_a_config_struct_is_no_command() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().find(|p| p.ends_with("crates")).expect("crates/");
    let found =
        word_lists(crates, &["alpheus-config/src", "alpheus-common/src/config", "alpheus-center/src/config", "alpheus-ipc/src/config"]);
    let mut known: Vec<String> = NOT_COMMANDS.iter().map(|(at, _)| (*at).to_owned()).collect();
    known.sort();
    let new: Vec<&String> = found.iter().filter(|f| !known.contains(f)).collect();
    assert!(new.is_empty(), "a list of words that may be a command: make it an Argv, or list it here: {new:?}");
    let gone: Vec<&String> = known.iter().filter(|k| !found.contains(k)).collect();
    assert!(gone.is_empty(), "listed but no longer there: {gone:?}");
}
