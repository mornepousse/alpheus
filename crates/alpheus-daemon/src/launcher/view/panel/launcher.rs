//! The launcher's modes (All, Apps, Windows, Commands and the prefixes' rows) read as a `Sheet`:
//! a tab per mode, a tile in a hue per source, the name over what says more about it, the
//! selected row's card with its actions, the footer's keys.
//!
//! See: docs/superpowers/specs/2026-12-01-menus-unify-design.md ("The launcher").

use super::{hit_sheet, pane_lines, render_sheet};
use crate::grid::{Hue, Style, Tint};
use crate::icons;
use crate::launcher::emoji;
use crate::launcher::matching::{Mode, Source, app_for_window, command_path, exec_program};
use crate::launcher::model::Launcher;
use crate::launcher::prefix::search_url;
use crate::launcher::tools::nav::{RowId, Trail as ToolTrail};
use crate::launcher::view::rows::{calc_text, more_lines, window_title};
use crate::launcher::view::sheet::{Card, CardAction, Field, Item, Sheet, SheetRow, Tile, Trail};
use crate::launcher::view::{BoxLayout, CALC_ICON, COMMAND_ICON, Click, Hint, PIN_ICON, SEARCH_ICON};
use crate::list::Boxed;
use std::borrow::Cow;

const OPEN_HINTS: [Hint; 3] = [(&["⏎"], "Open"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const FOCUS_HINTS: [Hint; 3] = [(&["⏎"], "Focus"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const RUN_HINTS: [Hint; 3] = [(&["⏎"], "Run"), (&["Tab"], "Mode"), (&["Esc"], "Close")];

/// Whether the launcher's panel draws `l`: a mode of the modes row, not the window switcher.
pub(in crate::launcher::view) fn drawn(l: &Launcher) -> bool {
    matches!(l.mode, Mode::All | Mode::Apps | Mode::Windows | Mode::Commands) && !l.is_switcher()
}

/// `l` drawn in `b`.
pub(in crate::launcher::view) fn render(l: &Launcher, b: &BoxLayout) -> Boxed {
    render_sheet(&sheet(l, page(b)), b)
}

/// Cell (column, row) of the box → what it hits: a tab is the mode it names.
pub(in crate::launcher::view) fn hit(l: &Launcher, b: &BoxLayout, column: u16, row: u16) -> Click {
    match hit_sheet(&sheet(l, page(b)), b, column, row) {
        Click::Tab(i) => Mode::CYCLE.get(i).map_or(Click::Inside, |m| Click::Mode(*m)),
        click => click,
    }
}

/// The items `b`'s pane holds whole: two lines each.
fn page(b: &BoxLayout) -> usize {
    (pane_lines(b) / 2).max(1)
}

/// The glyph of an app's or a window's tile when no loaded face has its own.
const FALLBACK: char = icons::GENERIC;

/// The hue of a source's tile, as the Tools menu's categories have theirs.
fn tint(source: Source) -> Tint {
    match source {
        Source::Window(_) => Tint::Accent2,
        Source::Command(_) | Source::Shell => Tint::Warn,
        Source::Calc | Source::Search | Source::Emoji(_) => Tint::Hue(Hue::Green),
        _ => Tint::Accent,
    }
}

fn tile(glyph: char, source: Source) -> Option<Tile> {
    Some(Tile { glyph, fallback: FALLBACK, tint: tint(source) })
}

/// The launcher's sheet: the `page` results from where the model's page starts, kept so the
/// selected one shows.
pub(in crate::launcher::view) fn sheet(l: &Launcher, page: usize) -> Sheet<'_> {
    let page = page.max(1);
    let mut first = l.top.min(l.results.len());
    if !l.selection_lost() && l.selected >= first + page {
        first = l.selected + 1 - page;
    }
    let shown = l.results.get(first..).unwrap_or(&[]);
    let rows: Vec<SheetRow> = shown.iter().take(page).map(|h| SheetRow::Item(item(l, h.source))).collect();
    let selected = (!l.selection_lost()).then(|| l.selected.checked_sub(first)).flatten().filter(|i| *i < rows.len());
    let hints: &'static [Hint] = match l.selected_hit().map(|h| h.source) {
        Some(Source::Window(_)) => &FOCUS_HINTS,
        Some(Source::Command(_) | Source::Shell) => &RUN_HINTS,
        _ => &OPEN_HINTS,
    };
    Sheet {
        field: Field { text: &l.query, placeholder: "", keys: &[] },
        tabs: Mode::CYCLE.iter().map(|m| Cow::Borrowed(m.label())).collect(),
        open_tab: Mode::CYCLE.iter().position(|m| *m == l.mode),
        rows,
        first,
        selected,
        follow: selected,
        top: 0,
        card: l.selected_hit().and_then(|h| card(l, h.source)),
        hints,
        letter_hints: None,
        message: l.message.as_deref(),
        empty: if l.catalog.is_none() { "scanning…" } else { "no match" },
    }
}

/// `source` as a row: its tile, its name, and under it what says more (the old right-aligned
/// kind when nothing does).
fn item(l: &Launcher, source: Source) -> Item<'_> {
    let apps = l.catalog.as_ref().map(|c| &c.apps[..]).unwrap_or(&[]);
    let commands = l.catalog.as_ref().map(|c| &c.commands[..]).unwrap_or(&[]);
    let (tile, name, description): (_, Cow<str>, Option<Cow<str>>) = match source {
        Source::App(i) => match apps.get(i) {
            Some(e) => {
                let more = e.generic_name.as_deref().or(e.comment.as_deref()).unwrap_or("application");
                (tile(icons::glyph(&e.id), source), Cow::Borrowed(&e.name[..]), Some(Cow::Borrowed(more)))
            }
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Window(i) => match l.windows.get(i) {
            Some(w) => (
                tile(icons::glyph(&w.class), source),
                Cow::Borrowed(window_title(w)),
                Some(Cow::Owned(format!("{} · {}", w.workspace, w.class))),
            ),
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Command(i) => {
            (tile(COMMAND_ICON, source), Cow::Borrowed(commands.get(i).map_or("", String::as_str)), Some("command".into()))
        }
        Source::Line(i) => (None, Cow::Borrowed(l.lines.get(i).map_or("", String::as_str)), None),
        Source::Entry(i) => match l.entries.as_ref().and_then(|e| e.items.get(i)) {
            Some(e) => (tile(COMMAND_ICON, source), Cow::Borrowed(&e.entry[..]), e.path.as_deref().map(Cow::Borrowed)),
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Calc => (tile(CALC_ICON, source), Cow::Owned(calc_text(l)), Some("calculator".into())),
        Source::Search => (tile(SEARCH_ICON, source), Cow::Owned(format!("Search the web: {}", typed(l))), Some("web".into())),
        Source::Emoji(offset) => {
            let (emoji, name) = emoji::at(offset).unwrap_or_default();
            (None, Cow::Owned(format!("{emoji}  {name}")), Some("emoji".into()))
        }
        Source::Shell => (tile(COMMAND_ICON, source), Cow::Owned(format!("Run in a shell: {}", typed(l))), Some("shell".into())),
        Source::Clip(i) => match l.clips.get(i) {
            Some(c) => (
                tile(if c.pinned { PIN_ICON } else { ' ' }, source),
                Cow::Borrowed(&c.first[..]),
                Some(Cow::Owned(more_lines(c.more_lines))),
            ),
            None => (None, Cow::Borrowed(""), None),
        },
        Source::ClipClear => (None, "Clear history".into(), Some("pins kept".into())),
        Source::Proc(i) => (None, Cow::Borrowed(l.procs.get(i).map_or("", |p| p.name.as_str())), None),
        Source::Tool(i) => match l.tool_rows().get(i) {
            Some(r) => {
                let category = match &r.trail {
                    ToolTrail::Category(c) if !c.is_empty() => Some(Cow::Borrowed(&c[..])),
                    _ => None,
                };
                (None, Cow::Borrowed(&r.text[..]), category)
            }
            None => (None, Cow::Borrowed(""), None),
        },
    };
    let name_style = if matches!(source, Source::Calc) && matches!(l.calc, Some(Err(_))) { Style::ERROR } else { Style::NORMAL };
    Item { tile, name, name_style, marks: &[], description, trail: Trail::default() }
}

/// What the `?`, `$` prefix's row was typed after it.
fn typed(l: &Launcher) -> &str {
    l.prefixed().map_or("", |(_, t)| t)
}

fn muted(t: Cow<'_, str>) -> (Cow<'_, str>, Style) {
    (t, Style::MUTED)
}

fn act(label: &'static str, keys: &[&'static str]) -> CardAction<'static> {
    let key = |i: usize| keys.get(i).map(|k| Cow::Borrowed(*k));
    CardAction { label: Cow::Borrowed(label), keys: [key(0), key(1)] }
}

/// The card of the selected `source`: what it is, then what Enter and the other keys do with it.
fn card(l: &Launcher, source: Source) -> Option<Card<'_>> {
    let copies = !l.config.copy.is_empty();
    let mut c = Card { tile: None, title: Cow::Borrowed(""), lines: Vec::new(), description: None, actions: Vec::new(), tail: None };
    match source {
        Source::App(i) => {
            let e = l.catalog.as_ref()?.apps.get(i)?;
            c.tile = tile(icons::glyph(&e.id), source);
            c.title = Cow::Borrowed(&e.name);
            c.lines.extend(e.generic_name.as_deref().map(|g| muted(g.into())));
            c.lines.extend(exec_program(&e.exec).map(|p| muted(format!("exec: {p}").into())));
            c.description = e.comment.as_deref();
            c.actions.push(act("Open", &["⏎"]));
            // Ctrl+Enter runs the first one (`Launcher::secondary`).
            c.actions.extend(e.actions.iter().enumerate().map(|(k, a)| CardAction {
                label: Cow::Borrowed(&a.name),
                keys: [(k == 0).then_some(Cow::Borrowed("Ctrl")), (k == 0).then_some(Cow::Borrowed("⏎"))],
            }));
        }
        Source::Window(i) => {
            let w = l.windows.get(i)?;
            let app = l.catalog.as_ref().and_then(|c| app_for_window(&c.apps, &w.class).and_then(|a| c.apps.get(a)));
            c.tile = tile(icons::glyph(&w.class), source);
            c.title = Cow::Borrowed(window_title(w));
            c.lines.push(muted(Cow::Borrowed(app.map_or(&w.class[..], |a| &a.name[..]))));
            c.lines.push(muted(format!("window · workspace {}", w.workspace).into()));
            c.actions.push(act("Focus", &["⏎"]));
        }
        Source::Command(i) => {
            let name = l.catalog.as_ref()?.commands.get(i)?;
            c.tile = tile(COMMAND_ICON, source);
            c.title = Cow::Borrowed(name);
            let path = command_path(&l.path_dirs, name).map(|p| p.display().to_string()).unwrap_or_else(|| "command on $PATH".into());
            c.lines.push(muted(path.into()));
            c.actions.push(act("Run in terminal", &["⏎"]));
            c.actions.push(act("Run in background", &["Ctrl", "⏎"]));
        }
        Source::Entry(i) => {
            let e = l.entries.as_ref()?.items.get(i)?;
            c.tile = tile(COMMAND_ICON, source);
            c.title = Cow::Borrowed(&e.entry);
            c.lines.extend(e.path.as_deref().map(|p| muted(p.into())));
            c.actions.push(act("Run", &["⏎"]));
        }
        Source::Calc => {
            c.tile = tile(CALC_ICON, source);
            c.title = Cow::Borrowed(l.query.trim());
            if l.calc.is_some() {
                c.lines.push((calc_text(l).into(), if matches!(l.calc, Some(Err(_))) { Style::ERROR } else { Style::NORMAL }));
            }
            if copies {
                c.actions.push(act("Copy", &["⏎"]));
                c.actions.push(act("Copy expression", &["Ctrl", "⏎"]));
            }
        }
        Source::Search => {
            let text = typed(l);
            c.tile = tile(SEARCH_ICON, source);
            c.title = Cow::Borrowed(text);
            c.lines.push(muted(search_url(&l.config.search, text).into()));
            c.actions.push(act("Search", &["⏎"]));
        }
        Source::Emoji(offset) => {
            let (emoji, name) = emoji::at(offset)?;
            c.title = Cow::Borrowed(name);
            c.lines.push((Cow::Borrowed(emoji), Style::NORMAL));
            if copies {
                c.actions.push(act("Copy", &["⏎"]));
                c.actions.push(act("Copy name", &["Ctrl", "⏎"]));
            }
        }
        Source::Shell => {
            c.tile = tile(COMMAND_ICON, source);
            c.title = Cow::Borrowed(typed(l));
            c.actions.push(act("Run in background", &["⏎"]));
            c.actions.push(act("Run in terminal", &["Ctrl", "⏎"]));
        }
        Source::Clip(i) => {
            let clip = l.clips.get(i)?;
            c.title = Cow::Borrowed(&clip.preview);
            c.actions.push(act("Copy", &["⏎"]));
            c.actions.push(act("Pin", &["Ctrl", "⏎"]));
            c.actions.push(act("Forget", &["Del"]));
        }
        Source::ClipClear => {
            c.title = Cow::Borrowed("Forget every copy");
            c.lines.push(muted("pinned ones stay".into()));
            c.actions.push(act("Clear", &["⏎"]));
        }
        Source::Tool(i) => {
            let row = l.tool_rows().get(i)?;
            c.title = Cow::Borrowed(&row.text);
            if let ToolTrail::Category(cat) = &row.trail
                && !cat.is_empty()
            {
                c.lines.push(muted(Cow::Borrowed(cat)));
            }
            // A binding is shown, never run: no key to tell.
            if !matches!(row.id, RowId::Bind(_)) {
                c.actions.push(act("Open", &["⏎"]));
            }
        }
        // A dmenu line and a process come with their own variants.
        Source::Line(_) | Source::Proc(_) => return None,
    }
    Some(c)
}

#[cfg(test)]
mod tests;
