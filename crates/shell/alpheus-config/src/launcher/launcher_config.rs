//! `LauncherConfig`, what launcher.toml gives once read and checked.

use crate::launcher::file_action_config::FileActionConfig;
use crate::launcher::files_config::FilesConfig;
use crate::launcher::prefixes::{Prefixes, check_prefixes};
use crate::launcher::skin_tone::SkinTone;
use crate::launcher::source_config::{SourceConfig, check_sources};
use crate::tools::tools_config::ToolsConfig;
use crate::wallpaper::WallpaperConfig;
use crate::wallpaper::validate as validate_wallpaper;
use alpheus_common::config::toml_errors::with_line;
use alpheus_common::exec::argv::{Argv, optional};
use alpheus_ipc::config::terminals::Terminals;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const ROWS_MIN: u16 = 3;
pub const ROWS_MAX: u16 = 30;
/// Bounds the history file: HISTORY_MAX lines of at most ~680 bytes (history::ID_MAX).
pub const HISTORY_MAX: usize = 1_000;
/// Maximum number of `[search_shortcuts]` entries accepted.
pub const SHORTCUTS_MAX: usize = 64;
/// Maximum length (in ASCII bytes) of a `[search_shortcuts]` key.
pub const SHORTCUT_KEY_MAX: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherConfig {
    /// `Terminal=true` apps: never held (the app manages its own terminal's lifetime).
    pub terminal: Argv,
    /// A $PATH command or typed shell text, Enter: held open after the command
    /// exits, so its output stays readable. Ctrl+Enter never uses this (it runs detached).
    pub terminal_hold: Argv,
    /// The calculator's copy command: the text goes on its stdin, never on
    /// its argv; None (`[]`) hides the action.
    pub copy: Option<Argv>,
    /// The `?` prefix's URL template (launcher 2): `{query}` is replaced by the percent-encoded
    /// text; empty disables the default search.
    pub search: String,
    /// Named `?` search shortcuts (`[search_shortcuts]`): `?key query` opens the matching URL
    /// template instead of `search`. Empty by default.
    pub search_shortcuts: BTreeMap<String, String>,
    /// Opens the search URL: the URL is appended as the last argument; None (`[]`) disables the prefix.
    pub open: Option<Argv>,
    /// Shift+Enter on a symbol: the symbol goes on its stdin after the box closes (`["wtype", "-"]`);
    /// None (`[]`) types nothing and Shift+Enter copies.
    pub type_argv: Option<Argv>,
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
    pub focus: Argv,
    /// Command sources: none by default.
    pub sources: Vec<SourceConfig>,
    /// The Tools menu's entries and categories, bounded.
    pub tools: ToolsConfig,
    /// The wallpaper picker; off by default (`dir` empty).
    pub wallpaper: WallpaperConfig,
    /// What this read cut past a bound (one line each, counts only): the caller logs them.
    pub notes: Vec<String>,
    /// The file's error as the help line says it (`launcher.toml ignored: …`), set by `read_config`
    /// when the file was invalid or unreadable and these are the defaults.
    pub ignored: Option<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        let terminals = Terminals::default();
        LauncherConfig {
            terminal: terminals.terminal,
            terminal_hold: terminals.terminal_hold,
            copy: Some(Argv::fixed(&["wl-copy"])),
            search: "https://duckduckgo.com/?q={query}".into(),
            search_shortcuts: BTreeMap::new(),
            open: Some(Argv::fixed(&["xdg-open"])),
            type_argv: None,
            skin_tone: SkinTone::None,
            rows: 10,
            proc_dir: PathBuf::from("/proc"),
            history: 200,
            prefixes: Prefixes::default(),
            files: FilesConfig::default(),
            focus: Argv::fixed(&["alpheus-wm", "focus-window", "{window}"]),
            sources: Vec::new(),
            tools: ToolsConfig::default(),
            wallpaper: WallpaperConfig::default(),
            notes: Vec::new(),
            ignored: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    terminal: Argv,
    terminal_hold: Argv,
    #[serde(deserialize_with = "optional")]
    copy: Option<Argv>,
    search: String,
    search_shortcuts: BTreeMap<String, String>,
    #[serde(deserialize_with = "optional")]
    open: Option<Argv>,
    #[serde(rename = "type", deserialize_with = "optional")]
    type_argv: Option<Argv>,
    skin_tone: SkinTone,
    rows: u16,
    proc_dir: PathBuf,
    history: usize,
    prefixes: Prefixes,
    recent_files: usize,
    query_history: usize,
    file_actions: Vec<FileActionConfig>,
    focus: Argv,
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
            search_shortcuts: d.search_shortcuts,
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
    /// Whether the `?` prefix is on: at least one URL template (`search` or `[search_shortcuts]`)
    /// and a program to open it with.
    pub fn search_enabled(&self) -> bool {
        (!self.search.is_empty() || !self.search_shortcuts.is_empty()) && self.open.is_some()
    }

    /// Absent → (defaults, None); unreadable/invalid → (defaults, Some("launcher.toml …")).
    pub fn load(path: &Path) -> (LauncherConfig, Option<String>) {
        match alpheus_common::files::read::read_bounded(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (LauncherConfig::default(), None),
            Err(e) => (LauncherConfig::default(), Some(format!("launcher.toml unreadable: {}", alpheus_base::log::kind_word(e.kind())))),
            Ok(s) => match Self::from_text(&s) {
                Ok(c) => (c, None),
                Err(m) => (LauncherConfig::default(), Some(format!("launcher.toml invalid: {m}"))),
            },
        }
    }

    /// Validation (every command is an `Argv`, checked as it is read; `[]` turns off copy, open and
    /// type):
    /// - skin_tone is one of its six words;
    /// - search empty, or a `<scheme>://` URL holding "{query}";
    /// - focus contains "{window}";
    /// - rows in ROWS_MIN..=ROWS_MAX, history ≤ HISTORY_MAX;
    /// - prefixes non-empty (`tools` and `files` may be empty: off), not starting with whitespace, none a
    ///   prefix of another (equal included);
    ///   a `tools` or `files` the file never sets (defaults `/` and `~`) that clashes is turned off with a note, one it sets is refused;
    /// - recent_files ≤ RECENT_MAX, query_history ≤ QUERIES_MAX, file_actions: `FilesConfig::checked`;
    /// - sources: `check_sources`;
    /// - tools: `ToolsConfig::checked` on the whole file, (its notes go to `notes`);
    /// - wallpaper: `wallpaper::validate`.
    pub fn from_text(s: &str) -> Result<LauncherConfig, String> {
        let mut r: Raw = toml::from_str(s).map_err(|e| with_line(s, &e))?;
        let mut notes = Vec::new();
        if !r.search.is_empty() && !r.search.contains("{query}") {
            return Err(
                "search: no \"{query}\" placeholder (expected a URL such as \"https://duckduckgo.com/?q={query}\", or \"\" to disable `?`)"
                    .into(),
            );
        }
        if !r.search.is_empty() && !has_scheme(&r.search) {
            return Err("search: not a URL (expected it to start with a scheme such as \"https://\", or \"\" to disable `?`)".into());
        }
        check_search_shortcuts(&r.search_shortcuts)?;
        if r.focus.program().contains("{window}") {
            return Err("focus[0] (the program) must not contain \"{window}\" (it names the compositor binary, not a window)".into());
        }
        if !r.focus.as_slice().iter().any(|a| a.contains("{window}")) {
            return Err("focus must contain \"{window}\" (the window to focus)".into());
        }
        check_limits(&r)?;
        check_prefixes(&mut r.prefixes, s, &mut notes)?;
        let files = FilesConfig::checked(r.recent_files, r.query_history, r.file_actions)?;
        check_sources(&r.sources)?;
        // Everything the file holds is checked, then the bounds cut.
        let tools = r.tools.checked(&mut |n| notes.push(n.to_string()))?;
        validate_wallpaper(&r.wallpaper)?;
        Ok(LauncherConfig {
            terminal: r.terminal,
            terminal_hold: r.terminal_hold,
            copy: r.copy,
            search: r.search,
            search_shortcuts: r.search_shortcuts,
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
            ignored: None,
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

/// `search_shortcuts`: at most `SHORTCUTS_MAX` entries, each key 1..=`SHORTCUT_KEY_MAX` lowercase
/// ASCII letters/digits/`-`/`_`, each URL a `<scheme>://` holding `{query}`.
fn check_search_shortcuts(shortcuts: &BTreeMap<String, String>) -> Result<(), String> {
    if shortcuts.len() > SHORTCUTS_MAX {
        return Err(format!("search_shortcuts: {} configured, at most {SHORTCUTS_MAX}", shortcuts.len()));
    }
    for (key, url) in shortcuts {
        let valid_key = !key.is_empty()
            && key.len() <= SHORTCUT_KEY_MAX
            && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'));
        if !valid_key {
            return Err(format!("search_shortcuts key must be 1 to {SHORTCUT_KEY_MAX} lowercase ASCII letters, digits, '-' or '_'"));
        }
        if !url.contains("{query}") {
            return Err(format!("search_shortcuts.{key}: no \"{{query}}\" placeholder"));
        }
        if !has_scheme(url) {
            return Err(format!("search_shortcuts.{key}: not a URL (expected it to start with a scheme such as \"https://\")"));
        }
    }
    Ok(())
}

/// Whether `url` starts with RFC 3986's `<scheme>://` (a letter, then letters, digits, `+`, `-`, `.`).
pub(crate) fn has_scheme(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once("://") else { return false };
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

pub fn config_path(config_dir: &Path) -> PathBuf {
    config_dir.join("launcher.toml")
}

/// launcher.toml from `config_dir` with the saved launcher values over it (the daemon holds them in
/// memory: the only way a launcher read reaches them): absent → defaults silently, invalid →
/// defaults + one `log` call and `ignored` for the help line; each saved value that no longer passes is named by its key, and each
/// bound a valid file went past (`LauncherConfig::notes`) is logged too, at each open.
pub fn read_config(config_dir: &Path, saved: &toml::Table, log: &mut dyn FnMut(&str)) -> LauncherConfig {
    let (mut config, warning, stale) = LauncherConfig::load_over(&config_path(config_dir), saved);
    if let Some(w) = warning {
        log(&w);
        config.ignored = Some(format!("launcher.toml ignored: {}", crate::bar::errors::screen_text(&w)));
    }
    for s in &stale {
        log(&format!("settings: a saved setting was not applied: {}", s.key));
    }
    for note in &config.notes {
        log(note);
    }
    config
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn a_fifo_named_launcher_toml_is_unreadable_and_does_not_block() {
        let dir = TempPath::dir("launcher-toml-fifo");
        let path = dir.join("launcher.toml");
        mkfifo(&path);
        let (config, message) = promptly(move || LauncherConfig::load(&path));
        assert_eq!(config, LauncherConfig::default());
        assert_eq!(message.as_deref(), Some("launcher.toml unreadable: invalid"));
    }
}
