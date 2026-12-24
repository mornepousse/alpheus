//! `Saved`, the saved values, one table per file their keys are in, and the place of a key in its table.

use alpheus_common::{
    settings::keys::{KEYS, Key, file::File},
    theme::saved::ThemeSaved,
};
use toml::{Table, Value};

/// The saved values, one table per file their keys are in. Each holds the keys as the file reads
/// them: `bar` at the top level of the settings file, `launcher` and `theme` the content of
/// their own tables (the key's path without its first segment).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub bar: Table,
    pub launcher: Table,
    pub theme: ThemeSaved,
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

/// `key`'s place in its table: the tables above it, outermost first, and its own name. A key always
/// has a name, so the type holds it apart: no caller meets an empty place.
pub(super) fn place(key: &Key) -> (Vec<&str>, &str) {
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

pub(super) fn dig<'a>(mut table: &'a Table, (parents, last): &(Vec<&str>, &str)) -> Option<&'a Value> {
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
