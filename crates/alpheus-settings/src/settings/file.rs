//! The settings file: what is in it (`Saved`), how it is read and printed, and how it reaches the
//! disk. Only the keys of the table are kept; the file is printed in the table's order so a diff of
//! it stays readable, and goes through `state_file` (owner-only directory, atomic rename, never a
//! link followed).

use alpheus_base::files::state_file::{PrivateRead, read_private, remove_private, write_private};
use alpheus_common::settings::keys::{File, KEYS, Key};
use alpheus_common::theme::saved::ThemeSaved;
use std::io;
use std::path::Path;
use toml::{Table, Value};

/// The file's name in the state directory.
const FILE: &str = "settings.toml";

/// Bytes read: a few hundred is typical, the cap is for a file that is not ours.
const READ_CAP: u64 = 16 * 1024;

/// The saved values, one table per file their keys are in. Each holds the keys as the file reads
/// them: `bar` at the top level of the settings file, `launcher` and `theme` the content of
/// their own tables (the key's path without its first segment).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub bar: Table,
    pub launcher: Table,
    pub theme: ThemeSaved,
}

/// `key`'s place in its table: the tables above it, outermost first, and its own name. A key always
/// has a name, so the type holds it apart: no caller meets an empty place.
fn place(key: &Key) -> (Vec<&str>, &str) {
    let path = match key.file {
        File::Bar => key.path,
        File::Launcher => key.path.strip_prefix("launcher.").unwrap_or(key.path),
        File::Theme => key.path.strip_prefix("theme.").unwrap_or(key.path),
    };
    match path.rsplit_once('.') {
        Some((parents, last)) => (parents.split('.').collect(), last),
        None => (Vec::new(), path),
    }
}

fn dig<'a>(mut table: &'a Table, (parents, last): &(Vec<&str>, &str)) -> Option<&'a Value> {
    for part in parents {
        table = table.get(*part)?.as_table()?;
    }
    table.get(*last)
}

/// `value` at `last` below the tables `parents` of `table`; a parent that is absent, or not a table,
/// becomes one.
fn put(table: &mut Table, parents: &[&str], last: &str, value: Value) {
    let Some((first, rest)) = parents.split_first() else {
        table.insert(last.to_string(), value);
        return;
    };
    let mut below = match table.remove(*first) {
        Some(Value::Table(below)) => below,
        _ => Table::new(),
    };
    put(&mut below, rest, last, value);
    table.insert(first.to_string(), Value::Table(below));
}

/// `last` below `parents` taken out of `table`, and the tables it leaves empty with it. Whether it was there.
fn take(table: &mut Table, parents: &[&str], last: &str) -> bool {
    let Some((first, rest)) = parents.split_first() else { return table.remove(last).is_some() };
    let Some(inner) = table.get_mut(*first).and_then(Value::as_table_mut) else { return false };
    let removed = take(inner, rest, last);
    if inner.is_empty() {
        table.remove(*first);
    }
    removed
}

impl Saved {
    fn table(&self, file: File) -> &Table {
        match file {
            File::Bar => &self.bar,
            File::Launcher => &self.launcher,
            File::Theme => self.theme.table(),
        }
    }

    fn table_mut(&mut self, file: File) -> &mut Table {
        match file {
            File::Bar => &mut self.bar,
            File::Launcher => &mut self.launcher,
            File::Theme => self.theme.table_mut(),
        }
    }

    /// The saved value of `key`, if any.
    pub fn get(&self, key: &Key) -> Option<&Value> {
        dig(self.table(key.file), &place(key))
    }

    /// `value` saved for `key`, replacing what was.
    pub fn set(&mut self, key: &Key, value: Value) {
        let (parents, last) = place(key);
        put(self.table_mut(key.file), &parents, last, value);
    }

    /// `key` no longer saved; the tables it leaves empty go too. Whether it was saved.
    pub fn remove(&mut self, key: &Key) -> bool {
        let (parents, last) = place(key);
        take(self.table_mut(key.file), &parents, last)
    }

    /// How many of the table's keys are saved.
    pub fn len(&self) -> usize {
        KEYS.iter().filter(|k| self.get(k).is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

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
        out.push_str(&format!("[{section}]\n"));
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
