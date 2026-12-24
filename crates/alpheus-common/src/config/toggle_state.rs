//! The state of a configured toggle: whether the keep-awake or night-light toggle is on, read from
//! the `state` setting you gave it.
//!
//! The panel asks when it opens and 300 ms after the toggle ran, and never watches. `file:<path>` is
//! on while the file exists; `process:<name>` is on while a process with that `comm` (the name the
//! kernel keeps for it) runs, found by one bounded scan of `/proc`. Anything that cannot be told is
//! `None`, and the row shows `·`.
//!
//! Never:
//! - write or create a file, or make a raw system call (guardrail
//!   `the_quick_model_and_its_state_reader_only_read`);
//! - run a command or start a thread (guardrail `the_tray_spawns_no_thread`, through its
//!   `NO_THREAD_NOR_COMMAND` list), or arm a timer (the table of timer and thread tokens in
//!   `nothing_resident_while_the_launcher_is_closed`);
//! - guess "off": a state that cannot be read is unknown, not off;
//! - panic (guardrail `the_quick_panel_has_no_panicking_path`).
//!
//! See: docs/features/quick-settings.md,
//! and docs/decisions.md ("A toggle's state that cannot be read shows `·`, never off").

use crate::theme::settings::read_capped;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The longest process name `/proc/<pid>/comm` holds (TASK_COMM_LEN − 1).
pub const COMM_MAX: usize = 15;

/// `/proc` entries looked at, at most.
pub const MAX_PROC_ENTRIES: usize = 4096;

/// A toggle's `state`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateForm {
    /// "": the row shows `·`.
    Unknown,
    /// `"file:<path>"`: on while the file exists. The path starts with `/`, `~/` or
    /// `$XDG_RUNTIME_DIR/`, the only two expansions (`expand`).
    File(String),
    /// `"process:<name>"`: on while a process with that `comm` runs.
    Process(String),
}

/// `state` as written in bar.toml; Err: why it is refused (without the key, which the caller adds).
pub fn state_form(s: &str) -> Result<StateForm, String> {
    if s.is_empty() {
        return Ok(StateForm::Unknown);
    }
    if let Some(path) = s.strip_prefix("file:") {
        let anchored = path.starts_with('/') || path.starts_with("~/") || path.starts_with("$XDG_RUNTIME_DIR/");
        if !anchored {
            return Err(format!("the file must be an absolute path (\"/…\", \"~/…\" or \"$XDG_RUNTIME_DIR/…\"), not {path:?}"));
        }
        if path.chars().any(char::is_control) {
            return Err(format!("the file path holds a control character: {path:?}"));
        }
        return Ok(StateForm::File(path.to_string()));
    }
    if let Some(name) = s.strip_prefix("process:") {
        if name.is_empty() || name.len() > COMM_MAX {
            return Err(format!("a process name is 1 to {COMM_MAX} bytes (as /proc/<pid>/comm keeps it), not {name:?}"));
        }
        if name.contains('/') || name.chars().any(char::is_control) {
            return Err(format!("a process name has no '/' nor control character: {name:?}"));
        }
        return Ok(StateForm::Process(name.to_string()));
    }
    Err(format!("expected \"\", \"file:<path>\" or \"process:<name>\", not {s:?}"))
}

/// The environment variable `key` as a directory, or None when it is unset or empty.
fn env_dir(key: &str, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match env(key) {
        Some(value) if !value.is_empty() => Some(PathBuf::from(value)),
        _ => None,
    }
}

/// `path` with `$XDG_RUNTIME_DIR/` or `~/` expanded from `env`; None when that variable is unset
/// or empty, or the path is not absolute.
pub fn expand(path: &str, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // `?` after a call that gives None ends the function with None: the path cannot be expanded.
    if let Some(rest) = path.strip_prefix("$XDG_RUNTIME_DIR/") {
        return Some(env_dir("XDG_RUNTIME_DIR", env)?.join(rest));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return Some(env_dir("HOME", env)?.join(rest));
    }
    if path.starts_with('/') { Some(PathBuf::from(path)) } else { None }
}

/// Whether a process named `name` runs: the `comm` of each numeric entry of `proc_root`, each read
/// capped, MAX_PROC_ENTRIES entries at most.
pub fn process_running(proc_root: &Path, name: &str) -> bool {
    scan(proc_root, name, MAX_PROC_ENTRIES)
}

/// Whether a `/proc` entry's name is a process id: only ASCII digits.
pub(super) fn is_process_id(entry_name: &OsStr) -> bool {
    match entry_name.to_str() {
        Some(text) => !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// `process_running`, `limit` entries at most. An entry that cannot be read counts toward the limit.
pub(super) fn scan(proc_root: &Path, name: &str, limit: usize) -> bool {
    let Ok(entries) = std::fs::read_dir(proc_root) else { return false };
    for entry in entries.take(limit) {
        let Ok(entry) = entry else { continue };
        if !is_process_id(&entry.file_name()) {
            continue;
        }
        // A process that ended since the listing has no `comm` to read: it is not the one.
        if let Ok(comm) = read_capped(&entry.path().join("comm"))
            && comm.trim_end_matches('\n') == name
        {
            return true;
        }
    }
    false
}

/// A toggle's state from its `state` setting: Some(on) for a file or a process; None for "", a form
/// bar.toml would have refused, a path that cannot be expanded, or a file whose existence cannot
/// be told (any error but "not found": never "off" on a guess).
pub fn read(state: &str, proc_root: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Option<bool> {
    match state_form(state).ok()? {
        StateForm::Unknown => None,
        StateForm::File(p) => expand(&p, env)?.try_exists().ok(),
        StateForm::Process(name) => Some(process_running(proc_root, &name)),
    }
}
