//! How many `.rs` files sit directly in one folder: at most 12. A wider folder is listed with its
//! count and only shrinks; a new one is cut into subfolders by subject. The daemon's own `src/`
//! root keeps its older ratchet (`ROOT_FILES`) and is not listed here. See docs/STYLE.md, rule 5.

use super::listed::{Found, compare};
use super::production_files;

/// A folder holds at most this many source files.
const CEILING: usize = 12;
/// A listed figure is exact.
const SLACK: usize = 0;
/// The folder `ROOT_FILES` already counts.
const DAEMON_ROOT: &str = "crates/alpheus-daemon/src";

/// Folders over the ceiling (workspace path, files).
const WIDE: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app", 26),
    ("crates/alpheus-center/src/ui", 21),
    ("crates/alpheus-common/src/backends", 19),
    ("crates/alpheus-common/src", 20),
    ("crates/alpheus-daemon/src/features/launcher", 22),
    ("crates/alpheus-daemon/src/features/notes", 13),
    ("crates/alpheus-daemon/src/features/quick", 16),
    ("crates/alpheus-daemon/src/sources/dbus", 17),
    ("crates/alpheus-lock/src", 16),
];

/// The production files directly in each folder, from a list of workspace paths.
pub fn widths<'a>(paths: impl Iterator<Item = &'a str>) -> Found {
    let mut found: Found = Vec::new();
    for path in paths {
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        match found.iter_mut().find(|(k, _)| k == dir) {
            Some(entry) => entry.1 += 1,
            None => found.push((dir.to_string(), 1)),
        }
    }
    found
}

fn measured() -> Found {
    let files = production_files(None);
    let mut found = widths(files.iter().map(|(rel, _)| rel.as_str()));
    found.retain(|(dir, n)| *n > CEILING && dir != DAEMON_ROOT);
    found
}

#[test]
fn no_folder_comes_to_hold_more_files_than_the_ceiling() {
    let (over, _) = compare(&measured(), WIDE, CEILING, SLACK, "group the files by subject into a subfolder");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_wide_folder_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), WIDE, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn files_are_counted_in_their_own_folder_only() {
    let paths = ["a/b/x.rs", "a/b/y.rs", "a/b/c/z.rs", "a/w.rs"];
    assert_eq!(widths(paths.into_iter()), [("a/b".to_string(), 2), ("a/b/c".to_string(), 1), ("a".to_string(), 1)]);
}
