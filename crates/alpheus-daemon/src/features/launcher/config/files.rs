//! The recent files' keys of launcher.toml: `recent_files`, `query_history` and `[[file_actions]]`.
//! (`prefixes.files` is with the other prefixes.)

use serde::Deserialize;

/// `recent_files`: 0 turns the files off, at most this many bookmarks are kept.
pub const RECENT_MAX: usize = 2_000;
/// `query_history`: 0 turns the history off (the file is never read nor written).
pub const QUERIES_MAX: usize = 200;
/// At most this many `[[file_actions]]` (Alt+1 to Alt+9).
pub const FILE_ACTIONS_MAX: usize = 9;
/// A file action's name: 1 to this many characters (not bytes).
pub const NAME_MAX: usize = 32;
/// The elements of `run` replaced by the file, whole: never part of an argument.
pub const PLACEHOLDERS: [&str; 4] = ["{path}", "{uri}", "{name}", "{dir}"];

/// One `[[file_actions]]` table: a program run on the selected file, no shell.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileActionConfig {
    pub name: String,
    pub run: Vec<String>,
}

/// The files' settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesConfig {
    /// Bookmarks kept; 0: no read, no Files tab, no prefix, no file row.
    pub recent_files: usize,
    /// Searches kept; 0: the file is never read nor written.
    pub query_history: usize,
    pub actions: Vec<FileActionConfig>,
}

impl Default for FilesConfig {
    fn default() -> Self {
        FilesConfig { recent_files: 500, query_history: 0, actions: Vec::new() }
    }
}

impl FilesConfig {
    /// Bounds: `recent_files` ≤ RECENT_MAX, `query_history` ≤ QUERIES_MAX; at most FILE_ACTIONS_MAX
    /// actions, each name 1 to NAME_MAX characters and unique; `run` with a non-blank program that is
    /// no placeholder, and at least one placeholder as a whole element (never inside an argument).
    pub fn checked(recent_files: usize, query_history: usize, actions: Vec<FileActionConfig>) -> Result<FilesConfig, String> {
        if recent_files > RECENT_MAX {
            return Err(format!("recent_files {recent_files} out of range 0 to {RECENT_MAX}"));
        }
        if query_history > QUERIES_MAX {
            return Err(format!("query_history {query_history} out of range 0 to {QUERIES_MAX}"));
        }
        if actions.len() > FILE_ACTIONS_MAX {
            return Err(format!("file_actions: {} configured, at most {FILE_ACTIONS_MAX}", actions.len()));
        }
        for (i, a) in actions.iter().enumerate() {
            check_action(i, a, &actions[..i])?;
        }
        Ok(FilesConfig { recent_files, query_history, actions })
    }

    /// Whether the recent files are read at all.
    pub fn on(&self) -> bool {
        self.recent_files > 0
    }
}

fn check_action(i: usize, a: &FileActionConfig, before: &[FileActionConfig]) -> Result<(), String> {
    let at = format!("file_actions[{i}]");
    if !(1..=NAME_MAX).contains(&a.name.chars().count()) {
        return Err(format!("{at}.name must be 1 to {NAME_MAX} characters"));
    }
    if before.iter().any(|o| o.name == a.name) {
        return Err(format!("{at}.name {:?} is used twice", a.name));
    }
    if a.run.first().is_none_or(|p| p.trim().is_empty()) {
        return Err(format!("{at}.run empty (expected: [\"program\", \"argument\", …])"));
    }
    if PLACEHOLDERS.iter().any(|p| a.run[0].contains(p)) {
        return Err(format!("{at}.run[0] (the program) must not be a placeholder"));
    }
    if !a.run.iter().any(|e| PLACEHOLDERS.contains(&e.as_str())) {
        return Err(format!("{at}.run must hold {{path}}, {{uri}}, {{name}} or {{dir}} as a whole argument"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
