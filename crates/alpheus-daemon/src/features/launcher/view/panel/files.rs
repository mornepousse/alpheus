//! The launcher's recent files as rows and a card: a tile by kind, the name with the marks, the
//! folder holding it as the description; the card adds the kind, the size and the modified date.
//! A name is arbitrary bytes, but the grid cleans every text it writes (`grid::write`), so a control
//! or bidi character in one never reaches a cell (`a_name_with_control_characters_is_drawn_safely`).

use crate::clock::LocalTime;
use crate::features::launcher::files::{FileKind, RecentFile};
use crate::features::launcher::matching::Source;
use crate::features::launcher::model::Launcher;
use crate::features::launcher::view::sheet::{Card, Item, Trail};
use crate::grid::Style;
use crate::icons::{FILE_ICON, FOLDER_ICON};
use std::borrow::Cow;

/// The width the folder line is cut to (middle, by characters).
const PARENT_WIDTH: usize = 48;

/// The folder line: the home shown as `~`, then cut in the middle with `…` when over `width`
/// characters (counted, never bytes).
pub fn parent_line<'a>(parent: &'a str, home: Option<&str>, width: usize) -> Cow<'a, str> {
    // A trailing `/` on `$HOME` would hide the folder from the `~` it stands for.
    let home = home.map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty());
    let shown = match home {
        Some(h) if parent == h => Cow::Borrowed("~"),
        Some(h) => match parent.strip_prefix(h).filter(|rest| rest.starts_with('/')) {
            Some(rest) => Cow::Owned(format!("~{rest}")),
            None => Cow::Borrowed(parent),
        },
        None => Cow::Borrowed(parent),
    };
    let width = width.max(1);
    let n = shown.chars().count();
    if n <= width {
        return shown;
    }
    let keep = width - 1;
    let (head, tail) = (keep.div_ceil(2), keep / 2);
    let start: String = shown.chars().take(head).collect();
    let end: String = shown.chars().skip(n - tail).collect();
    Cow::Owned(format!("{start}…{end}"))
}

/// A byte count as `812 B`, `1.5 KB`, `5.0 MB`, `3.0 GB`.
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS.get(unit).copied().unwrap_or("GB"))
}

fn glyph(f: &RecentFile) -> char {
    if f.kind == FileKind::Folder { FOLDER_ICON } else { FILE_ICON }
}

/// A file row: its tile, its name (dim and noted `missing` when it is gone), its folder.
pub(in crate::features::launcher::view) fn file_item(l: &Launcher, index: usize, file: usize) -> Item<'_> {
    let Some(f) = l.recent.as_ref().and_then(|r| r.get(file)) else {
        return Item {
            tile: None,
            name: Cow::Borrowed(""),
            name_style: Style::NORMAL,
            marks: &[],
            description: None,
            tall: false,
            trail: Trail::default(),
        };
    };
    let source = Source::File(file);
    let (name_style, note) = if f.missing { (Style::MUTED, Some(Cow::Borrowed("missing"))) } else { (Style::NORMAL, None) };
    Item {
        tile: super::launcher::tile(glyph(f), source),
        name: Cow::Borrowed(f.name()),
        name_style,
        marks: l.row_marks(index),
        description: Some(parent_line(f.parent(), l.home.as_deref(), PARENT_WIDTH)),
        tall: false,
        trail: Trail { note, ..Trail::default() },
    }
}

/// The card of a file: its kind, its folder, and what `stat` found. Its actions come with the keys.
pub(in crate::features::launcher::view) fn file_card(l: &Launcher, file: usize) -> Option<Card<'_>> {
    let f = l.recent.as_ref()?.get(file)?;
    let mut c = Card {
        tile: super::launcher::tile(glyph(f), Source::File(file)),
        title: Cow::Borrowed(f.name()),
        lines: Vec::new(),
        description: None,
        actions: Vec::new(),
        picked: None,
        tail: None,
    };
    let kind = if f.kind == FileKind::Folder { "folder" } else { "file" };
    c.lines.push((Cow::Borrowed(kind), Style::MUTED));
    c.lines.push((parent_line(f.parent(), l.home.as_deref(), PARENT_WIDTH), Style::MUTED));
    if f.missing {
        c.lines.push((Cow::Borrowed("missing"), Style::WARN));
    }
    if let Some(facts) = f.facts {
        // A folder's own size is the filesystem's, not its content's: the date alone.
        if f.kind == FileKind::File {
            c.lines.push((Cow::Owned(size_text(facts.size)), Style::MUTED));
        }
        let t = LocalTime::from_epoch(facts.mtime);
        c.lines.push((Cow::Owned(format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute)), Style::MUTED));
    }
    Some(c)
}

#[cfg(test)]
mod tests;
