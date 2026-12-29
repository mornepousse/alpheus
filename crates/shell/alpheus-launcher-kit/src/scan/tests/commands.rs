//! The tests of `scan/commands.rs`.

use super::testing::*;
use crate::scan::commands::MAX_ENTRIES_PER_PATH_DIR;
use crate::scan::commands::{MAX_COMMANDS, scan_commands, scan_commands_capped};
use std::fs;
use std::os::unix::fs::symlink;

#[test]
fn commands_are_executable_files_sorted_and_unique() {
    let r = temp("commands");
    let (a, b) = (r.join("a"), r.join("b"));
    fs::create_dir_all(a.join("subdir")).unwrap();
    fs::create_dir_all(&b).unwrap();
    executable(&a.join("tool"));
    executable(&a.join(".tool-wrapped"));
    fs::write(a.join("notes"), "plain\n").unwrap();
    executable(&r.join("target"));
    symlink(r.join("target"), a.join("linked")).unwrap();
    symlink(r.join("nowhere"), b.join("dangling")).unwrap();
    executable(&b.join("tool"));
    executable(&b.join("other"));
    assert_eq!(scan_commands(&[a, b, r.join("missing")]), ["linked", "other", "tool"]);
}

/// Through `scan_commands_capped` with a small limit: the real one (80,000 entries) would
/// write that many files per test run.
#[test]
fn the_path_scan_looks_at_a_bounded_number_of_entries_per_dir() {
    let r = temp("path-budget");
    let bin = r.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for i in 0..10 {
        executable(&bin.join(format!("cmd-{i}")));
    }
    assert_eq!(scan_commands_capped(std::slice::from_ref(&bin), MAX_COMMANDS, 5).len(), 5, "only the first 5 entries looked at");
    assert_eq!(scan_commands_capped(&[bin], MAX_COMMANDS, MAX_ENTRIES_PER_PATH_DIR).len(), 10);
}
