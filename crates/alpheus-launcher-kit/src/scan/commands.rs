//! The scan of `$PATH`: the executable files, sorted and unique, bounded per folder.

use alpheus_common::exec::scope::is_executable_file;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub const MAX_COMMANDS: usize = 20_000;
/// Directory entries looked at per $PATH dir, whatever their kind (bounds a pathological
/// directory of mostly-non-executable files: the budget below is on commands actually found).
pub(super) const MAX_ENTRIES_PER_PATH_DIR: usize = 4 * MAX_COMMANDS;

/// Dot files are skipped (NixOS wrappers' `.foo-wrapped`), as are names that are not UTF-8.
pub fn scan_commands(path_dirs: &[PathBuf]) -> Vec<String> {
    scan_commands_capped(path_dirs, MAX_COMMANDS, MAX_ENTRIES_PER_PATH_DIR)
}

/// `scan_commands` with its limits injected (tests use small ones).
pub(super) fn scan_commands_capped(path_dirs: &[PathBuf], max: usize, entries_per_dir: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    'dirs: for dir in path_dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for (looked, e) in entries.flatten().enumerate() {
            if looked >= entries_per_dir {
                break;
            }
            let Ok(name) = e.file_name().into_string() else { continue };
            if name.starts_with('.') || seen.contains(&name) || !is_executable_file(&e.path()) {
                continue;
            }
            seen.insert(name);
            if seen.len() >= max {
                break 'dirs;
            }
        }
    }
    let mut commands: Vec<String> = seen.into_iter().collect();
    commands.sort();
    commands
}
