//! The pad drawn as rows of cells: title, wrapped text with caret and selection, help row.
//!
//! Never: panic or log.
//! See: docs/features/notes.md

use crate::draw::look::Look;
use crate::draw::row::{self, Row};
use crate::draw::span;
use crate::edit::notes::Notes;
use crate::edit::refusal::Refusal;
use crate::tabs::list::Tabs;
use crate::tabs::name::{READ_ONLY_NAME, name_of};
use crate::text::lines::{lines, locate};
use crate::text::marks::{Mark, line_around, mark_of};
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::widgets::boxed::{self, Boxed};

pub const COLUMNS: u16 = 60;
pub const TEXT_ROWS: u16 = 14;
pub const MIN_COLUMNS: u16 = 24;
pub const MIN_TEXT_ROWS: u16 = 3;
/// The ring row of the title: `Notes` or the tabs.
pub const TITLE_ROW: u16 = 1;

const HINT: &str = "Type here. Esc closes; the text is kept.";
pub(super) const HELP: &str = "esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick";
/// From two tabs: the tab keys (Ctrl+Tab is in the docs; Alt+digit does the same).
pub(super) const HELP_TABS: &str = "esc close · ctrl+t new · ctrl+w close tab · alt+1-9 tab";
pub(super) const HELP_READ_ONLY: &str = "esc close · ctrl+c copy";

/// The text rows' first column.
pub(super) const TEXT_LEFT: u16 = 2;

/// The longest status word (`not saved`, `read only`): the tab row never reaches into it.
const STATUS_CELLS: u16 = 9;

/// Rows: ring, title, separator, `text_rows` text rows, separator, help, ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotesLayout {
    pub columns: u16,
    pub rows: u16,
    pub text_top: u16,
    pub text_rows: u16,
    pub text_columns: u16,
}

/// 60 columns, 14 text rows, fitted to the output: never more than `output_columns − 2` columns nor
/// less than `MIN_COLUMNS` (or the output's width if smaller), never fewer than `MIN_TEXT_ROWS` rows.
pub fn layout(output_columns: u16, output_rows: u16) -> NotesLayout {
    let columns = COLUMNS.min(output_columns.saturating_sub(2)).max(MIN_COLUMNS.min(output_columns));
    let text_rows = TEXT_ROWS.min(output_rows.saturating_sub(6)).max(MIN_TEXT_ROWS);
    NotesLayout { columns, rows: text_rows + 6, text_top: 3, text_rows, text_columns: columns.saturating_sub(4) }
}

/// The wrap width: one cell is kept for the caret at a row's end.
pub fn wrap_width(b: &NotesLayout) -> u16 {
    b.text_columns.saturating_sub(1).max(1)
}

/// The cells the tab row may use: from the text's first column to the status word, a blank apart.
pub fn tab_room(b: &NotesLayout) -> u16 {
    b.columns.saturating_sub(2 + TEXT_LEFT + STATUS_CELLS + 1)
}

/// The showing tab's name, from its text as it is now; a refused file shows no text.
fn current_name(n: &Notes) -> String {
    match n.read_only {
        Some(Refusal::NotOurs | Refusal::Unreadable) => READ_ONLY_NAME.to_string(),
        _ => name_of(n.pad.text()),
    }
}

/// The title row: `Notes` alone, or the tabs, and the status word flush right.
fn title_row(g: &mut Grid, n: &Notes, b: &NotesLayout, tabs: &Tabs) {
    let end = b.columns.saturating_sub(2);
    // `read only` in warn, `not saved` in error, the others muted.
    let status_style = if n.read_only.is_some() {
        Style::WARN
    } else if n.save_failed {
        Style::ERROR
    } else {
        Style::MUTED
    };
    match row::fit(tabs, &current_name(n), tab_room(b)) {
        Row::Title => {
            g.write(TEXT_LEFT, end, "Notes", Style::BOLD_ACCENT);
        }
        Row::Narrow(text) => {
            g.write(TEXT_LEFT, end, &text, Style::BOLD_ACCENT);
        }
        Row::Tabs(spans) => {
            for s in &spans {
                let style = match s.look {
                    Look::Current => Style::BOLD_ACCENT,
                    Look::Other => Style::MUTED,
                    Look::Warn => Style::WARN,
                };
                g.write(TEXT_LEFT + s.column, end, &s.text, style);
            }
        }
    }
    let status = n.status();
    g.write(end.saturating_sub(alpheus_bar::layout::grid::text_width(status)), end, status, status_style);
}

/// One wrapped row of text (`shown`, starting at byte `start` of the pad) written from `TEXT_LEFT`
/// up to `text_end`, the selected scalars in the selected style, other search matches in ACCENT,
/// and the rest in `base`.
fn write_line(
    g: &mut Grid,
    shown: &str,
    start: usize,
    text_end: u16,
    selection: Option<&std::ops::Range<usize>>,
    matches: &[std::ops::Range<usize>],
    base: Style,
) {
    let mut x = TEXT_LEFT;
    let mut at = start;
    let mut rest = shown;
    while let Some(c) = rest.chars().next() {
        // A scalar and the zero-width marks glued to it, written together so NFC composes.
        let mut len = c.len_utf8();
        for m in rest.get(len..).unwrap_or("").chars() {
            if alpheus_bar::layout::grid::char_width(m) != 0 {
                break;
            }
            len += m.len_utf8();
        }
        let cluster = rest.get(..len).unwrap_or("");
        let style = if selection.is_some_and(|s| s.contains(&at)) {
            Style::SELECTED
        } else if matches.iter().any(|r| r.contains(&at)) {
            Style::ACCENT
        } else {
            base
        };
        x = g.write(x, text_end, cluster, style);
        at += len;
        rest = rest.get(len..).unwrap_or("");
    }
}

/// The text under the caret: its scalar and the zero-width marks glued to it, or a blank at a
/// row's end (`under` is the scalar, `None` there).
fn caret_cluster(text: &str, caret: usize, under: Option<char>) -> &str {
    match under {
        Some(c) => {
            let mut len = c.len_utf8();
            for m in text.get(caret + len..).unwrap_or("").chars() {
                if alpheus_bar::layout::grid::char_width(m) != 0 {
                    break;
                }
                len += m.len_utf8();
            }
            text.get(caret..caret + len).unwrap_or(" ")
        }
        None => " ",
    }
}

pub fn render(n: &Notes, b: &NotesLayout, tabs: &Tabs) -> Boxed {
    let end = b.columns.saturating_sub(2);
    let mut rows: Vec<Grid> = (0..b.rows).map(|_| Grid::empty(b.columns)).collect();
    let mut set = |r: u16, f: &dyn Fn(&mut Grid)| {
        if let Some(g) = rows.get_mut(usize::from(r)) {
            f(g);
        }
    };
    set(TITLE_ROW, &|g| title_row(g, n, b, tabs));
    // Text rows.
    let text = n.pad.text();
    let ls = lines(text, wrap_width(b));
    let selection = n.pad.selection();
    let find_matches: &[std::ops::Range<usize>] = n.find().map_or(&[], |f| f.matches.as_slice());
    let text_end = TEXT_LEFT + b.text_columns;
    for r in 0..b.text_rows {
        let Some(line) = ls.get(n.top() + usize::from(r)) else { break };
        let Some(shown) = text.get(line.start..line.end) else { continue };
        set(b.text_top + r, &|g| write_line(g, shown, line.start, text_end, selection.as_ref(), find_matches, row_style(text, line.start)));
    }
    // The caret: the cell under it, or a blank one at a row's end.
    let (row, col) = locate(text, &ls, n.pad.caret());
    if let Some(r) = row.checked_sub(n.top()).filter(|r| *r < usize::from(b.text_rows)) {
        let under = n.pad.text().get(n.pad.caret()..).and_then(|s| s.chars().next()).filter(|c| *c != '\n');
        let on_row = ls.get(row).is_some_and(|l| n.pad.caret() < l.end);
        let shown = caret_cluster(text, n.pad.caret(), under.filter(|_| on_row));
        set(b.text_top + r as u16, &|g| {
            let x = g.write(TEXT_LEFT + col, text_end, shown, Style::ACTIVE);
            // A read-only pad never invites typing.
            if text.is_empty() && n.read_only.is_none() {
                g.write(x + 1, text_end, &truncate(HINT, text_end.saturating_sub(x + 1)), Style::MUTED);
            }
        });
    }
    // Help row: the last message in the warning colour, else the keys.
    let help = if n.read_only.is_some() {
        HELP_READ_ONLY
    } else if tabs.several() {
        HELP_TABS
    } else {
        HELP
    };
    set(b.text_top + b.text_rows + 1, &|g| {
        if let Some(f) = n.find() {
            let (right, right_style) = if f.query.is_empty() {
                ("type to find · esc done".to_string(), Style::MUTED)
            } else if f.matches.is_empty() {
                ("0/0 · esc".to_string(), Style::WARN)
            } else {
                (format!("{}/{} · ⏎ next", f.current.unwrap_or(0) + 1, f.matches.len()), Style::MUTED)
            };
            let right_w = alpheus_bar::layout::grid::text_width(&right);
            let right_col = end.saturating_sub(right_w);
            let x = g.write(TEXT_LEFT, end, "/ ", Style::BOLD_ACCENT);
            let query_end = right_col.saturating_sub(1).max(x);
            g.write(x, query_end, &truncate(&f.query, query_end.saturating_sub(x)), Style::NORMAL);
            if right_col > x {
                g.write(right_col, end, &right, right_style);
            }
        } else if let Some(m) = n.message() {
            g.write(TEXT_LEFT, end, &truncate(m, b.text_columns), Style::WARN);
        } else {
            g.write(TEXT_LEFT, end, help, Style::MUTED);
        }
    });
    boxed::boxed(&rows, &[2, usize::from(b.text_top + b.text_rows)], None)
}

/// The style of the rows of the logical line holding byte `at`: its mark's, so every wrapped row of
/// a line takes it, whether or not the line's first row is on screen.
fn row_style(text: &str, at: usize) -> Style {
    mark_style(mark_of(text.get(line_around(text, at)).unwrap_or("")))
}

fn mark_style(m: Mark) -> Style {
    match m {
        Mark::Plain => Style::NORMAL,
        Mark::Heading => Style::BOLD,
        Mark::Comment | Mark::Done => Style::hue(Hue::Green),
        Mark::Alert => Style::ERROR,
    }
}

/// The text cell under (`column`, `row`) in ring coordinates, as (visible text row, column in the
/// text area); `None` on the title, the separators, the help row and the frame.
pub fn hit(b: &NotesLayout, column: u16, row: u16) -> Option<(usize, u16)> {
    let r = row.checked_sub(b.text_top).filter(|r| *r < b.text_rows)?;
    let c = column.checked_sub(TEXT_LEFT).filter(|c| *c < b.text_columns)?;
    Some((usize::from(r), c))
}

/// The tab under `column` of the title row (ring coordinates, as `hit`; the caller checks the row).
pub fn tab_hit(n: &Notes, b: &NotesLayout, tabs: &Tabs, column: u16) -> Option<usize> {
    let column = column.checked_sub(TEXT_LEFT)?;
    match row::fit(tabs, &current_name(n), tab_room(b)) {
        Row::Tabs(spans) => span::tab_at(&spans, column),
        Row::Title | Row::Narrow(_) => None,
    }
}
