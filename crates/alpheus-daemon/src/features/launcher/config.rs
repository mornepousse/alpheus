//! launcher.toml, optional, read at each open of the launcher. Absent: defaults, no message. Invalid:
//! defaults and one line in the daemon's log, never an abort.
//!
//! See: docs/configuration.md (every key and default).

mod files;
mod prefixes;
mod saved;
mod sources;
mod symbols;
#[cfg(test)]
mod tests;

use super::tools::config::{self as tools_config, ToolsConfig};
use crate::features::wallpaper::{self, WallpaperConfig};
use alpheus_common::config::terminals::Terminals;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use files::{FILE_ACTIONS_MAX, FileActionConfig, FilesConfig, PLACEHOLDERS, QUERIES_MAX, RECENT_MAX};
pub use prefixes::Prefixes;
use prefixes::check_prefixes;
use sources::check_sources;
pub use sources::{LINE_MAX, LINE_PLACEHOLDER, MAX_SOURCES, NAME_MAX, SourceConfig};
pub use symbols::SkinTone;
use symbols::check_type;

pub const ROWS_MIN: u16 = 3;
pub const ROWS_MAX: u16 = 30;
/// Bounds the history file: HISTORY_MAX lines of at most ~680 bytes (history::ID_MAX).
pub const HISTORY_MAX: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherConfig {
    /// `Terminal=true` apps: never held (the app manages its own terminal's lifetime).
    pub terminal: Vec<String>,
    /// A $PATH command or typed shell text, Enter: held open after the command
    /// exits, so its output stays readable. Ctrl+Enter never uses this (it runs detached).
    pub terminal_hold: Vec<String>,
    /// The calculator's copy command: the text goes on its stdin, never on
    /// its argv; empty hides the action.
    pub copy: Vec<String>,
    /// The `?` prefix's URL template (launcher 2): `{query}` is replaced by the percent-encoded
    /// text; empty disables the prefix.
    pub search: String,
    /// Opens the search URL: the URL is appended as the last argument; empty disables the prefix.
    pub open: Vec<String>,
    /// Shift+Enter on a symbol: the symbol goes on its stdin after the box closes (`["wtype", "-"]`);
    /// empty types nothing and Shift+Enter copies.
    pub type_argv: Vec<String>,
    /// The tone `:` applies to tone-capable symbols at copy or type time.
    pub skin_tone: SkinTone,
    pub rows: u16,
    /// Which pids the kill list lists: `/proc`, or an absolute folder shaped like it (a test's own,
    /// holding links to only its children). Only the list is narrowed: start times, ancestors and
    /// signals always use the real `/proc`.
    pub proc_dir: PathBuf,
    /// Entries kept; 0 disables the history (never read, never written).
    pub history: usize,
    pub prefixes: Prefixes,
    /// Recent files, the query history and the file actions (`recent_files`, `query_history`,
    /// `[[file_actions]]`).
    pub files: FilesConfig,
    pub focus: Vec<String>,
    /// Command sources: none by default.
    pub sources: Vec<SourceConfig>,
    /// The Tools menu's entries and categories, bounded.
    pub tools: ToolsConfig,
    /// The wallpaper picker; off by default (`dir` empty).
    pub wallpaper: WallpaperConfig,
    /// What this read cut past a bound (one line each, counts only): the caller logs them.
    pub notes: Vec<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        let terminals = Terminals::default();
        LauncherConfig {
            terminal: terminals.terminal,
            terminal_hold: terminals.terminal_hold,
            copy: vec!["wl-copy".into()],
            search: "https://duckduckgo.com/?q={query}".into(),
            open: vec!["xdg-open".into()],
            type_argv: Vec::new(),
            skin_tone: SkinTone::None,
            rows: 10,
            proc_dir: PathBuf::from("/proc"),
            history: 200,
            prefixes: Prefixes::default(),
            files: FilesConfig::default(),
            focus: vec!["wm-set".into(), "focus-window".into(), "{window}".into()],
            sources: Vec::new(),
            tools: ToolsConfig::default(),
            wallpaper: WallpaperConfig::default(),
            notes: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    terminal: Vec<String>,
    terminal_hold: Vec<String>,
    copy: Vec<String>,
    search: String,
    open: Vec<String>,
    #[serde(rename = "type")]
    type_argv: Vec<String>,
    skin_tone: SkinTone,
    rows: u16,
    proc_dir: PathBuf,
    history: usize,
    prefixes: Prefixes,
    recent_files: usize,
    query_history: usize,
    file_actions: Vec<FileActionConfig>,
    focus: Vec<String>,
    sources: Vec<SourceConfig>,
    tools: ToolsConfig,
    wallpaper: WallpaperConfig,
}

impl Default for Raw {
    fn default() -> Self {
        let d = LauncherConfig::default();
        Raw {
            terminal: d.terminal,
            terminal_hold: d.terminal_hold,
            copy: d.copy,
            search: d.search,
            open: d.open,
            type_argv: d.type_argv,
            skin_tone: d.skin_tone,
            rows: d.rows,
            proc_dir: d.proc_dir,
            history: d.history,
            prefixes: d.prefixes,
            recent_files: d.files.recent_files,
            query_history: d.files.query_history,
            file_actions: d.files.actions,
            focus: d.focus,
            sources: d.sources,
            tools: d.tools,
            wallpaper: d.wallpaper,
        }
    }
}

impl LauncherConfig {
    /// Whether the `?` prefix is on: a URL template and a program to open it with.
    pub fn search_enabled(&self) -> bool {
        !self.search.is_empty() && !self.open.is_empty()
    }

    /// Absent → (defaults, None); unreadable/invalid → (defaults, Some("launcher.toml …")).
    pub fn load(path: &Path) -> (LauncherConfig, Option<String>) {
        match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (LauncherConfig::default(), None),
            Err(e) => (LauncherConfig::default(), Some(format!("launcher.toml unreadable: {}", crate::log::kind_word(e.kind())))),
            Ok(s) => match Self::from_text(&s) {
                Ok(c) => (c, None),
                Err(m) => (LauncherConfig::default(), Some(format!("launcher.toml invalid: {m}"))),
            },
        }
    }

    /// Validation:
    /// - terminal, terminal_hold and focus: non-empty, with a non-blank program (copy may be
    ///   empty, otherwise the same rule);
    /// - type may be empty, otherwise the same rule as copy; skin_tone is one of its six words;
    /// - search empty, or a `<scheme>://` URL holding "{query}"; open may be empty, otherwise the same rule as copy;
    /// - focus contains "{window}";
    /// - rows in ROWS_MIN..=ROWS_MAX, history ≤ HISTORY_MAX;
    /// - prefixes non-empty (`tools` and `files` may be empty: off), not starting with whitespace, none a
    ///   prefix of another (equal included);
    ///   a `tools` or `files` the file never sets (defaults `/` and `~`) that clashes is turned off with a note, one it sets is refused;
    /// - recent_files ≤ RECENT_MAX, query_history ≤ QUERIES_MAX, file_actions: `FilesConfig::checked`;
    /// - sources: `check_sources`;
    /// - tools: `tools_config::validate` on the whole file, then `tools_config::bounded` (its notes go to `notes`);
    /// - wallpaper: `wallpaper::validate`.
    pub fn from_text(s: &str) -> Result<LauncherConfig, String> {
        let mut r: Raw = toml::from_str(s).map_err(|e| with_line(s, &e))?;
        let mut notes = Vec::new();
        for (key, command) in [("terminal", &r.terminal), ("terminal_hold", &r.terminal_hold), ("focus", &r.focus)] {
            if command.first().is_none_or(|p| p.trim().is_empty()) {
                return Err(format!("{key} empty (expected: [\"program\", \"argument\", …])"));
            }
        }
        check_optional_argvs(&r.copy, &r.open, &r.type_argv)?;
        if !r.search.is_empty() && !r.search.contains("{query}") {
            return Err(
                "search: no \"{query}\" placeholder (expected a URL such as \"https://duckduckgo.com/?q={query}\", or \"\" to disable `?`)"
                    .into(),
            );
        }
        if !r.search.is_empty() && !has_scheme(&r.search) {
            return Err("search: not a URL (expected it to start with a scheme such as \"https://\", or \"\" to disable `?`)".into());
        }
        if r.focus.first().is_some_and(|p| p.contains("{window}")) {
            return Err("focus[0] (the program) must not contain \"{window}\" (it names the compositor binary, not a window)".into());
        }
        if !r.focus.iter().any(|a| a.contains("{window}")) {
            return Err("focus must contain \"{window}\" (the window to focus)".into());
        }
        check_limits(&r)?;
        check_prefixes(&mut r.prefixes, s, &mut notes)?;
        let files = FilesConfig::checked(r.recent_files, r.query_history, r.file_actions)?;
        check_sources(&r.sources)?;
        let mut tools = r.tools;
        tools_config::number(&mut tools);
        // Everything the file holds is checked, then the bounds cut.
        tools_config::validate(&tools)?;
        let tools = tools_config::bounded(tools, &mut |n| notes.push(n.to_string()));
        wallpaper::validate(&r.wallpaper)?;
        Ok(LauncherConfig {
            terminal: r.terminal,
            terminal_hold: r.terminal_hold,
            copy: r.copy,
            search: r.search,
            open: r.open,
            type_argv: r.type_argv,
            skin_tone: r.skin_tone,
            rows: r.rows,
            proc_dir: r.proc_dir,
            history: r.history,
            prefixes: r.prefixes,
            files,
            focus: r.focus,
            sources: r.sources,
            tools,
            wallpaper: r.wallpaper,
            notes,
        })
    }
}

/// `rows`, `proc_dir` and `history`.
fn check_limits(r: &Raw) -> Result<(), String> {
    if !(ROWS_MIN..=ROWS_MAX).contains(&r.rows) {
        return Err(format!("rows {} out of range {ROWS_MIN} to {ROWS_MAX}", r.rows));
    }
    if !r.proc_dir.is_absolute() {
        return Err("proc_dir must be an absolute path".into());
    }
    if r.history > HISTORY_MAX {
        return Err(format!("history {} out of range 0 to {HISTORY_MAX}", r.history));
    }
    Ok(())
}

/// `copy`, `open` and `type` may be empty (the feature is off), otherwise their program is not blank.
fn check_optional_argvs(copy: &[String], open: &[String], type_argv: &[String]) -> Result<(), String> {
    if copy.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("copy: empty program (expected: [\"program\", \"argument\", …], or [] for no copy)".into());
    }
    if open.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("open: empty program (expected: [\"program\", \"argument\", …], or [] to disable `?`)".into());
    }
    check_type(type_argv)
}

/// A TOML error as logged: its message unquoted and the line it is on (from its span; no text of
/// the file).
fn with_line(text: &str, e: &toml::de::Error) -> String {
    let message = unquoted(e.message());
    match e.span() {
        Some(span) => {
            let line = 1 + text.as_bytes().iter().take(span.start).filter(|b| **b == b'\n').count();
            format!("{message}, line {line}")
        }
        None => message,
    }
}

/// `message` with every double-quoted run (backslash escapes honoured) replaced by `"…"`: toml
/// quotes the offending value in a type error (`invalid type: string "…"`), and a `run` written as
/// one string can hold a secret the log must not get. The error kind and the key names stay.
fn unquoted(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut chars = message.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            out.push(c);
            continue;
        }
        out.push_str("\"…\"");
        while let Some(q) = chars.next() {
            match q {
                '\\' => {
                    chars.next();
                }
                '"' => break,
                _ => {}
            }
        }
    }
    out
}

/// Whether `url` starts with RFC 3986's `<scheme>://` (a letter, then letters, digits, `+`, `-`, `.`).
fn has_scheme(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once("://") else { return false };
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

pub fn config_path(config_dir: &Path) -> PathBuf {
    config_dir.join("launcher.toml")
}
