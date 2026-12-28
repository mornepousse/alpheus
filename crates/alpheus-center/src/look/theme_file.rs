//! The Theme tab's data and its one write: the theme list, and `theme.toml`'s lines edited in place.
//! The list has display names; the lines are `theme`, `mode`, `module_colors` and `style` (everything
//! else is kept byte for byte).
//!
//! The tab's code name is Appearance (`app/center/tabs/appearance/mod.rs`, `views/appearance/mod.rs`). The text editing
//! (`set_one`, `set_keys`) is pure and takes and returns strings; `write_settings` is the one
//! function that touches the disk.
//!
//! `writable` says where a choice goes before any write: `theme.toml`, or the daemon's settings file
//! when `theme.toml` cannot be written (a link into the store, a read-only folder).
//!
//! Never:
//! - open `theme.toml` to find out whether it is writable (`access(2)` only, so no inotify event
//!   wakes the daemon's watch);
//! - overwrite a `theme.toml` it could not read: that is an error, not an empty file;
//! - leave a half-written file or a temporary file behind: it writes a temporary file beside
//!   the target and renames it, and removes the temporary file when that fails;
//! - replace a symlinked `theme.toml` by a regular file: the link's target is what gets replaced.
//!
//! See: docs/features/themes.md, docs/features/control-center.md (Theme).

use alpheus_common::files::read::read_bounded;
use alpheus_common::files::replace::replace_file;
use alpheus_common::theme::settings::THEME_FILE;
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// Index of the first `[table]` / `[[array]]` header line, or the line count.
fn first_header(lines: &[&str]) -> usize {
    lines.iter().position(|l| l.trim_start().starts_with('[')).unwrap_or(lines.len())
}

/// Whether `line` is the `key = ...` line (indentation allowed). A longer key that starts with
/// `key` does not count: what follows the key must be the `=`.
fn is_key_line(line: &str, key: &str) -> bool {
    match line.trim_start().strip_prefix(key) {
        Some(rest) => rest.trim_start().starts_with('='),
        None => false,
    }
}

/// `text` with the top-level `key = "value"` line replaced in place (indentation and line ending
/// kept, the old value and any trailing comment dropped), or inserted: after the last top-level
/// key line; else before the first table (and the comment lines glued to it); else at the end.
fn set_one(text: &str, key: &str, value: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let header = first_header(&lines);
    let is_key = |l: &str| {
        let body = l.trim_start();
        !body.is_empty() && !body.starts_with('#')
    };
    let mine = lines[..header].iter().position(|l| is_key_line(l, key));
    if let Some(i) = mine {
        let line = lines[i];
        let indent = &line[..line.len() - line.trim_start().len()];
        let ending = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let mut out = lines[..i].concat();
        let _ = write!(out, "{indent}{key} = \"{value}\"{ending}");
        out.push_str(&lines[i + 1..].concat());
        return out;
    }
    let after_key = lines[..header].iter().rposition(|l| is_key(l)).map(|i| i + 1);
    let (pos, before_header) = if let Some(p) = after_key {
        (p, false)
    } else {
        let mut p = header;
        while p > 0 && header < lines.len() && lines[p - 1].trim_start().starts_with('#') {
            p -= 1;
        }
        (p, header < lines.len())
    };
    let mut out = lines[..pos].concat();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "{key} = \"{value}\"");
    // A table (or its comment) right after: keep a blank line between.
    let next_has_text = match lines.get(pos) {
        Some(l) => !l.trim().is_empty(),
        None => false,
    };
    if before_header && next_has_text {
        out.push('\n');
    }
    out.push_str(&lines[pos..].concat());
    out
}

/// `theme.toml` text with each top-level `(key, value)` line set, in order (a key not listed is left
/// alone). Every other line is kept byte for byte: comments, blank lines, `opacity`, the
/// `[colors]` overrides. A replaced line loses its own trailing comment.
pub fn set_keys(text: &str, keys: &[(&str, &str)]) -> String {
    let mut out = text.to_string();
    for (key, value) in keys {
        out = set_one(&out, key, value);
    }
    out
}

/// Whether a failed write of theme.toml is the filesystem saying it is read-only to us, which the
/// daemon's settings file answers; any other error stays an error.
pub(crate) fn falls_back(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem)
}

/// Writes the `(key, value)` lines into `dir/theme.toml`: reads it (absent: empty), edits it with
/// `set_keys`, creates `dir` if needed, then writes a temporary file beside it and renames it.
/// An unreadable existing file is an error, never overwritten.
pub fn write_settings(dir: &Path, keys: &[(&str, &str)]) -> io::Result<()> {
    let path = dir.join(THEME_FILE);
    let old = match read_bounded(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    // Keeps a symlinked theme.toml a link: a read-only target is an error `falls_back` knows.
    replace_file(&path, set_keys(&old, keys).as_bytes(), 0o666)
}

#[cfg(test)]
mod fifo_tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn saving_over_a_fifo_theme_toml_is_an_error_and_does_not_block() {
        let dir = TempPath::dir("appearance-fifo");
        mkfifo(&dir.join(THEME_FILE));
        let path = dir.to_path_buf();
        let error = promptly(move || write_settings(&path, &[("theme", "nord")])).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
}
