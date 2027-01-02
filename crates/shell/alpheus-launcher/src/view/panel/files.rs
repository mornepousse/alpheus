//! The launcher's recent files as rows and a card.
//!
//! A row is a tile by kind, the name with the marks and the
//! folder holding it as the description; the card adds the kind, the size and the modified date.
//! A name is arbitrary bytes, but the grid cleans every text it writes (`grid::write`), so a control
//! or bidi character in one never reaches a cell (`a_name_with_control_characters_is_drawn_safely`).

use crate::files::action_row::{ActionRow, row_actions};
use crate::files::preview::preview_content::PreviewContent;
use crate::matching::source::Source;
use crate::state::action_list::ActionList;
use crate::state::launcher::Launcher;
use crate::state::launcher::files::Recall;
use crate::view::box_layout::BoxLayout;
use crate::view::hints::Hint;
use crate::view::sheet::Sheet;
use crate::view::sheet::card::Card;
use crate::view::sheet::card_action::CardAction;
use crate::view::sheet::field::Field;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::icons::{FILE_ICON, FOLDER_ICON};
use alpheus_base::sys::clock::LocalTime;
use alpheus_launcher_kit::files::file_kind::FileKind;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::borrow::Cow;

/// The most lines of a text head the card is given (the card draws as many as fit).
const PREVIEW_LINES: usize = 64;
/// The footer while Ctrl+K's list is open.
const LIST_HINTS: [Hint; 2] = [(&["⏎"], "Run"), (&["Esc"], "Back")];
/// The footer while the sheet of recent searches is open.
const RECALL_HINTS: [Hint; 3] = [(&["⏎"], "Use"), (&["Del"], "Forget"), (&["Esc"], "Back")];

/// The folder line: the home shown as `~`. It is cut to the room it has when drawn (`Item::path`,
/// `Card::path`: the middle goes).
pub fn parent_line<'a>(parent: &'a str, home: Option<&str>) -> Cow<'a, str> {
    // A trailing `/` on `$HOME` would hide the folder from the `~` it stands for.
    let home = home.map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty());
    match home {
        Some(h) if parent == h => Cow::Borrowed("~"),
        Some(h) => match parent.strip_prefix(h).filter(|rest| rest.starts_with('/')) {
            Some(rest) => Cow::Owned(format!("~{rest}")),
            None => Cow::Borrowed(parent),
        },
        None => Cow::Borrowed(parent),
    }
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
pub(in crate::view) fn file_item(l: &Launcher, index: usize, file: usize) -> Item<'_> {
    let Some(f) = l.recent.as_ref().and_then(|r| r.get(file)) else {
        return Item {
            tile: None,
            name: Cow::Borrowed(""),
            name_style: Style::NORMAL,
            marks: &[],
            description: None,
            path: false,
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
        description: Some(parent_line(f.parent(), l.home.as_deref())),
        path: true,
        tall: false,
        trail: Trail { note, ..Trail::default() },
    }
}

/// The card of a file: its kind, its folder, and what `stat` found. Its actions are the list's (`action_row::row_actions`).
pub(in crate::view) fn file_card(l: &Launcher, file: usize) -> Option<Card<'_>> {
    let f = l.recent.as_ref()?.get(file)?;
    let mut c = Card {
        tile: super::launcher::tile(glyph(f), Source::File(file)),
        title: Cow::Borrowed(f.name()),
        lines: Vec::new(),
        path: None,
        description: None,
        whole: false,
        actions: Vec::new(),
        picked: None,
        tail: None,
    };
    let kind = if f.kind == FileKind::Folder { "folder" } else { "file" };
    c.lines.push((Cow::Borrowed(kind), Style::MUTED));
    c.path = Some(c.lines.len());
    c.lines.push((parent_line(f.parent(), l.home.as_deref()), Style::MUTED));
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
    c.actions = row_actions(l, Source::File(file)).into_iter().map(card_action).collect();
    Some(c)
}

/// The card while Quick Look shows `file`: its name and folder, then the head of a text file, `no
/// preview` and the facts when there is nothing to show, or nothing under the title for a thumbnail
/// (the pane is left blank for `preview_cells`). No actions: Esc ends it.
pub(in crate::view) fn preview_card(l: &Launcher, file: usize) -> Option<Card<'_>> {
    let f = l.recent.as_ref()?.get(file)?;
    let content = l.preview()?;
    let mut c = Card::bare();
    c.tile = super::launcher::tile(glyph(f), Source::File(file));
    c.title = Cow::Borrowed(f.name());
    match content {
        PreviewContent::Thumb(_) => {}
        PreviewContent::Text(t) => {
            c.path = Some(0);
            c.lines.push((parent_line(f.parent(), l.home.as_deref()), Style::MUTED));
            c.lines.extend(t.lines().take(PREVIEW_LINES).map(|line| (Cow::Borrowed(line), Style::NORMAL)));
        }
        PreviewContent::Loading => {
            c.path = Some(0);
            c.lines.push((parent_line(f.parent(), l.home.as_deref()), Style::MUTED));
            c.lines.push((Cow::Borrowed("…"), Style::MUTED));
        }
        PreviewContent::Nothing => {
            c.path = Some(0);
            c.lines.push((parent_line(f.parent(), l.home.as_deref()), Style::MUTED));
            c.lines.push((Cow::Borrowed("no preview"), Style::MUTED));
            if let Some(facts) = f.facts {
                c.lines.push((Cow::Owned(size_text(facts.size)), Style::MUTED));
            }
        }
    }
    Some(c)
}

/// The cells under the preview card's title that a thumbnail fills: (first column, first row, end
/// column, end row), the card's columns less its margins and the rows from under the title (the tile's
/// two rows and the name) to the blank row the card keeps at its foot. `None` unless a thumbnail is
/// shown and the box has room for the card and for them.
pub fn preview_cells(l: &Launcher, b: &BoxLayout) -> Option<(u16, u16, u16, u16)> {
    if !matches!(l.preview(), Some(PreviewContent::Thumb(_))) {
        return None;
    }
    let g = super::geometry(b);
    let (c0, c1) = g.card?;
    let (x0, x1) = (c0 + 2, c1.checked_sub(2)?);
    let top = u16::try_from(g.pane_top).ok()?;
    let (y0, y1) = (top + 4, top.checked_add(u16::try_from(g.pane_rows).ok()?)?.checked_sub(1)?);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

/// `preview_cells` in pixels: (x, y, width, height), given where the rows start (`origin`, the
/// frame's side and top), a row's height and the pixel edge of each column. The cells are in the
/// ring's coordinates and `boxed::boxed` drops the ring, so a cell lies one column and one row
/// before them, lower by the sheet's look's lift as every shape is (`row_y`).
pub fn preview_area(
    l: &Launcher,
    b: &BoxLayout,
    origin: (u32, u32),
    row_height: u32,
    edge: impl Fn(usize) -> u32,
) -> Option<(u32, u32, u32, u32)> {
    let (x0, y0, x1, y1) = preview_cells(l, b)?;
    let (x0, x1) = (usize::from(x0).saturating_sub(1), usize::from(x1).saturating_sub(1));
    // The launcher's sheet is `Look::Classic` (`launcher::sheet`): its lift is 0, kept in the sum.
    let lift = i64::from(Look::Classic.lift()) * i64::from(row_height) / i64::from(alpheus_bar::widgets::list::EIGHTHS);
    let row = |r: u16| origin.1.saturating_add(u32::from(r.saturating_sub(1)) * row_height).saturating_add_signed(-lift as i32);
    let (px0, px1) = (origin.0 + edge(x0), origin.0 + edge(x1));
    let (py0, py1) = (row(y0), row(y1));
    Some((px0, py0, px1.saturating_sub(px0), py1.saturating_sub(py0)))
}

/// Ctrl+K's open list in the place of the results: one line per action with its keys at the right
/// (`Ctrl ⏎`), the action picked, and the row's card kept without its actions (the list is them).
/// `base` is the sheet of the results, its field, tabs and layout kept.
pub(in crate::view) fn action_sheet<'a>(l: &'a Launcher, list: &ActionList, mut base: Sheet<'a>) -> Sheet<'a> {
    base.rows = row_actions(l, list.source)
        .into_iter()
        .map(|row| {
            let note = Some(Cow::Owned(row.keys.join(" ")));
            SheetRow::Item(Item {
                tile: None,
                name: row.label,
                name_style: Style::NORMAL,
                marks: &[],
                description: None,
                path: false,
                tall: false,
                trail: Trail { note, ..Trail::default() },
            })
        })
        .collect();
    base.first = 0;
    base.top = 0;
    base.selected = Some(list.picked).filter(|p| *p < base.rows.len());
    base.follow = base.selected;
    if let Some(c) = base.card.as_mut() {
        c.actions.clear();
        c.picked = None;
    }
    base.hints = &LIST_HINTS;
    base.letter_hints = None;
    base
}

/// Ctrl+R's sheet of recent searches in the place of the results: the field holds what was typed to
/// narrow them, under the crumb `Recent searches`; one line per kept search, the picked one banded.
pub(in crate::view) fn recall_sheet<'a>(recall: &'a Recall, mut base: Sheet<'a>) -> Sheet<'a> {
    base.field = Field { text: &recall.filter, placeholder: "".into(), keys: &[], crumb: Some("Recent searches"), masked: false };
    base.rows = recall
        .shown()
        .into_iter()
        .map(|q| {
            SheetRow::Item(Item {
                tile: None,
                name: Cow::Borrowed(q),
                name_style: Style::NORMAL,
                marks: &[],
                description: None,
                path: false,
                tall: false,
                trail: Trail::default(),
            })
        })
        .collect();
    base.first = 0;
    base.top = 0;
    base.selected = Some(recall.selected).filter(|p| *p < base.rows.len());
    base.follow = base.selected;
    base.card = None;
    base.hints = &RECALL_HINTS;
    base.letter_hints = None;
    base.empty = "No recent searches";
    base
}

/// An action of the list as a line of the card: its label and up to three keys.
pub(in crate::view) fn card_action(row: ActionRow<'_>) -> CardAction<'_> {
    let key = |i: usize| row.keys.get(i).map(|k| Cow::Borrowed(*k));
    CardAction { keys: [key(0), key(1), key(2)], label: row.label }
}
