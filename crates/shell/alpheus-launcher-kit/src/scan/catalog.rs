//! `Catalog`, what one scan found: the applications and the commands.

use super::apps::scan_apps;
use super::commands::scan_commands;
use super::scan_env::ScanEnv;
use crate::desktop::desktop_entry::DesktopEntry;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Catalog {
    /// Shown apps, sorted by name (case-insensitive) then id.
    pub apps: Vec<DesktopEntry>,
    /// Executable file names on $PATH, sorted, unique (first dir wins), at most MAX_COMMANDS.
    pub commands: Vec<String>,
}

pub fn scan(env: &ScanEnv) -> Catalog {
    Catalog { apps: scan_apps(env), commands: scan_commands(&env.path_dirs) }
}
