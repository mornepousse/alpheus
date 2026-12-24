//! The settings file: what is in it (`Saved`), how it is read and printed, and how it reaches the
//! disk. Only the keys of the table are kept; the file is printed in the table's order so a diff of
//! it stays readable, and goes through `state_file` (owner-only directory, atomic rename, never a
//! link followed).

use crate::settings::saved::{Saved, dig, place};
use alpheus_base::files::state_file::{PrivateRead, read_private, remove_private, write_private};
use alpheus_common::settings::keys::KEYS;
use alpheus_common::settings::keys::file::File;
use std::fmt::Write as _;
use std::{io, path::Path};
use toml::{Table, Value};

/// The file's name in the state directory.
const FILE: &str = "settings.toml";

/// Bytes read: a few hundred is typical, the cap is for a file that is not ours.
const READ_CAP: u64 = 16 * 1024;

/// What a read of the file found.
#[derive(Debug, PartialEq)]
pub enum ReadFile {
    Absent,
    /// The saved values, and the names of the keys that are not in the table (ignored).
    Read(Saved, Vec<String>),
    /// A link, a directory or someone else's file, or a directory that is not ours.
    NotOurs,
    TooLarge,
    /// Not text, or not TOML.
    Invalid,
}

/// The paths `table` holds that are not keys of the table: the first segment that leads to none.
fn unknown(table: &Table, prefix: &str, out: &mut Vec<String>) {
    for (name, value) in table {
        let path = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
        if KEYS.iter().any(|k| k.path == path) {
            continue;
        }
        let leads = KEYS.iter().any(|k| k.path.starts_with(&format!("{path}.")));
        match value {
            Value::Table(inner) if leads => unknown(inner, &path, out),
            _ => out.push(path),
        }
    }
}

/// The saved values a settings text holds, and the names of the keys it holds that the table does
/// not list. None of them is kept; a wrongly typed value of a listed key is kept for the checks.
/// A text that is not TOML: None.
pub fn parse(text: &str) -> Option<(Saved, Vec<String>)> {
    let doc: Table = toml::from_str(text).ok()?;
    let mut saved = Saved::default();
    // The settings file's own layout: `bar` keys by path, `[launcher]` and `[theme]` by the rest.
    for key in KEYS {
        let found = match key.file {
            File::Bar => dig(&doc, &place(key)),
            File::Launcher => doc.get("launcher").and_then(Value::as_table).and_then(|t| dig(t, &place(key))),
            File::Theme => doc.get("theme").and_then(Value::as_table).and_then(|t| dig(t, &place(key))),
        };
        if let Some(value) = found {
            saved.set(key, value.clone());
        }
    }
    let mut unknown_keys = Vec::new();
    unknown(&doc, "", &mut unknown_keys);
    Some((saved, unknown_keys))
}

/// A key as TOML writes it: bare when it can be.
fn key_text(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        name.to_string()
    } else {
        Value::String(name.to_string()).to_string()
    }
}

/// A value on one line, a table as an inline table.
pub fn inline(value: &Value) -> String {
    match value {
        Value::Table(t) => {
            let items: Vec<String> = t.iter().map(|(k, v)| format!("{} = {}", key_text(k), inline(v))).collect();
            if items.is_empty() { "{}".to_string() } else { format!("{{ {} }}", items.join(", ")) }
        }
        Value::Array(a) => format!("[{}]", a.iter().map(inline).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

/// The file's text: the keys at the top first, then one `[section]` per group of keys, each in the
/// table's order. Empty when nothing is saved.
pub fn print(saved: &Saved) -> String {
    let mut root: Vec<String> = Vec::new();
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for key in KEYS {
        let Some(value) = saved.get(key) else { continue };
        let (section, name) = key.path.rsplit_once('.').unwrap_or(("", key.path));
        let line = format!("{} = {}", key_text(name), inline(value));
        if section.is_empty() {
            root.push(line);
        } else if let Some((_, lines)) = sections.iter_mut().find(|(s, _)| s == section) {
            lines.push(line);
        } else {
            sections.push((section.to_string(), vec![line]));
        }
    }
    let mut out = String::new();
    for line in &root {
        out.push_str(line);
        out.push('\n');
    }
    for (section, lines) in &sections {
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = writeln!(out, "[{section}]");
        for line in lines {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The settings file of `state_dir`, if it is there and ours.
pub fn read(state_dir: &Path) -> ReadFile {
    match read_private(state_dir, FILE, READ_CAP) {
        PrivateRead::Absent => ReadFile::Absent,
        PrivateRead::NotOurs | PrivateRead::Failed => ReadFile::NotOurs,
        PrivateRead::TooLarge(_) => ReadFile::TooLarge,
        PrivateRead::Bytes(bytes) => match String::from_utf8(bytes).ok().as_deref().and_then(parse) {
            Some((saved, unknown)) => ReadFile::Read(saved, unknown),
            None => ReadFile::Invalid,
        },
    }
}

/// `saved` to the file, or the file removed when nothing is saved. A file the next start would
/// refuse as too large is not written: the one on disk stays.
pub fn write(state_dir: &Path, saved: &Saved) -> io::Result<()> {
    if saved.is_empty() {
        return remove_private(state_dir, FILE);
    }
    let text = print(saved);
    if text.len() as u64 > READ_CAP {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "settings file too large"));
    }
    write_private(state_dir, FILE, text.as_bytes())
}
