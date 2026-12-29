//! displays.toml through core's bounded read and durable replacement.

use crate::displays::profiles;
use alpheus_common::temp_path::{TempPath, mkfifo, promptly};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

const HEADER: &str = "# alpheus's display profiles";

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_fifo_displays_toml_is_unreadable() {
    let dir = TempPath::dir("displays-toml-fifo");
    let path = dir.join("displays.toml");
    mkfifo(&path);
    let message = promptly(move || profiles::load(&path).1).unwrap();
    assert!(message.starts_with("displays.toml unreadable:"), "{message}");
}

#[test]
fn a_linked_displays_toml_stays_a_link_and_its_target_is_written() {
    let dir = TempPath::dir("replace-linked");
    let (link, target) = (dir.join("displays.toml"), dir.join("dotfiles.toml"));
    fs::write(&target, "old").unwrap();
    symlink(&target, &link).unwrap();
    profiles::save(&link, &[]).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(fs::read_to_string(&target).unwrap().starts_with(HEADER));
}

#[test]
fn a_link_planted_at_a_fixed_temporary_name_is_not_followed() {
    let dir = TempPath::dir("replace-planted");
    let (path, victim) = (dir.join("displays.toml"), dir.join("victim"));
    fs::write(&victim, "mine").unwrap();
    symlink(&victim, dir.join("displays.toml.tmp")).unwrap();
    profiles::save(&path, &[]).unwrap();
    assert_eq!(fs::read_to_string(&victim).unwrap(), "mine");
    assert!(fs::read_to_string(&path).unwrap().starts_with(HEADER));
}

#[test]
fn a_failed_rename_leaves_no_temporary_file() {
    let dir = TempPath::dir("replace-failed");
    let path = dir.join("displays.toml");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("keep"), "x").unwrap();
    assert!(profiles::save(&path, &[]).is_err());
    assert_eq!(names(&dir), ["displays.toml"]);
}
