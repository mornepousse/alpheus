//! The launcher's modes read as a `Sheet`: All, Apps, Windows, Commands and the prefixes' rows.
//!
//! It has a tab per mode, a tile in a hue per source, the name over what says more about it, the
//! selected row's card with its actions, the footer's keys.
//!
//! See: docs/features/launcher.md ("How it is built").

use super::chips::hit_sheet;
use super::launcher_cards::{act, app_card, calc_card, clip_card, command_card, muted, proc_card, snippet_card, tool_card, window_card};
use super::launcher_items::{proc_item, symbol_item};
use super::launcher_text::{CLIPBOARD_PLACEHOLDER, PROCESSES_PLACEHOLDER, empty, hints, prefix_placeholder};
use super::{files, pane_lines, render_sheet};
use crate::files::action_row::row_actions;
use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::matching::timer_query::duration_text;
use crate::prefix::{resolve_search, search_url};
use crate::state::launcher::Launcher;
use crate::tools::nav::trail::Trail as ToolTrail;
use crate::view::box_layout::BoxLayout;
use crate::view::click::Click;
use crate::view::glyph_check::{AllDrawn, GlyphCheck};
use crate::view::icons::{CALC_ICON, COMMAND_ICON, PIN_ICON, SEARCH_ICON, SNIPPET_ICON};
use crate::view::rows::{calc_text, more_lines, window_title};
use crate::view::sheet::Sheet;
use crate::view::sheet::card::Card;
use crate::view::sheet::field::Field;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::icons;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_launcher_kit::symbols;
use alpheus_vocab::timer::timer_chip::TIMER;
use std::borrow::Cow;

/// The glyph of an app's or a window's tile when no loaded face has its own.
const FALLBACK: char = icons::GENERIC;

/// Whether the launcher's panel draws `l`: every mode but the Tools menu, which has its own sheet.
pub(in crate::view) fn drawn(l: &Launcher) -> bool {
    l.mode != Mode::Tools
}

/// `l` drawn in `b`.
pub(in crate::view) fn render(l: &Launcher, b: &BoxLayout, glyphs: &mut dyn GlyphCheck) -> Boxed {
    render_sheet(&sheet(l, page(l, b), glyphs), b)
}

/// Cell (column, row) of the box → what it hits: a tab is the mode it names.
pub(in crate::view) fn hit(l: &Launcher, b: &BoxLayout, column: u16, row: u16, eighth: u8) -> Click {
    match hit_sheet(&sheet(l, page(l, b), &mut AllDrawn), b, column, row, eighth) {
        Click::Tab(i) => l.cycle().get(i).map_or(Click::Inside, |m| Click::Mode(*m)),
        click => click,
    }
}

/// The lines of a row: one for the menus whose rows carry no description (a script's lines, the
/// history's copies), two for the others.
fn row_lines(l: &Launcher) -> usize {
    match l.mode {
        Mode::Clipboard => 1,
        Mode::Script if l.entries.is_none() && !l.columns => 1,
        _ => 2,
    }
}

/// The items `b`'s pane holds, at most `launcher.toml`'s `rows`: what the model pages by.
pub(in crate::view) fn page(l: &Launcher, b: &BoxLayout) -> usize {
    (pane_lines(b) / row_lines(l)).clamp(1, usize::from(l.config.rows).max(1))
}

/// The hue of a source's tile, as the Tools menu's categories have theirs.
fn tint(source: Source) -> Tint {
    match source {
        Source::Window(_) => Tint::Accent2,
        Source::Command(_) | Source::Shell => Tint::Warn,
        Source::Calc | Source::Search | Source::Symbol(_) | Source::Snippet(_) => Tint::Hue(Hue::Green),
        Source::File(_) => Tint::Hue(Hue::Cyan),
        _ => Tint::Accent,
    }
}

#[expect(clippy::unnecessary_wraps, reason = "every caller fills a card's `Option<Tile>` field with it")]
pub(in crate::view) fn tile(glyph: char, source: Source) -> Option<Tile> {
    Some(Tile { glyph, fallback: FALLBACK, tint: tint(source) })
}

/// The launcher's sheet: the `page` results from where the model's page starts, kept so the
/// selected one shows.
pub(in crate::view) fn sheet<'a>(l: &'a Launcher, page: usize, glyphs: &mut dyn GlyphCheck) -> Sheet<'a> {
    let page = page.max(1);
    let mut first = l.top.min(l.results.len());
    if !l.selection_lost() && l.selected >= first + page {
        first = l.selected + 1 - page;
    }
    let shown = l.results.get(first..).unwrap_or(&[]);
    let rows: Vec<SheetRow> =
        shown.iter().take(page).enumerate().map(|(i, h)| SheetRow::Item(item(l, first + i, h.source, glyphs))).collect();
    let selected = (!l.selection_lost()).then(|| l.selected.checked_sub(first)).flatten().filter(|i| *i < rows.len());
    let tabs = l.has_modes();
    let placeholder = match l.mode {
        Mode::Clipboard => Cow::Borrowed(CLIPBOARD_PLACEHOLDER),
        Mode::Processes => Cow::Borrowed(PROCESSES_PLACEHOLDER),
        Mode::All if tabs => Cow::Owned(prefix_placeholder(l)),
        _ => Cow::Borrowed(""),
    };
    let s = Sheet {
        look: Look::Classic,
        field: Field { text: &l.query, placeholder, keys: &[], crumb: l.prompt.as_deref().filter(|_| l.is_script()), masked: l.password },
        tabs: if tabs { l.cycle().iter().map(|m| Cow::Borrowed(m.label())).collect() } else { Vec::new() },
        open_tab: l.cycle().iter().position(|m| *m == l.mode).filter(|_| tabs),
        rows,
        first,
        selected,
        follow: selected,
        top: 0,
        card: l.selected_hit().and_then(|h| card(l, h.source)),
        hints: hints(l),
        letter_hints: None,
        message: l.message.as_deref(),
        empty: empty(l),
    };
    match (&l.recall, &l.action_list) {
        (Some(recall), _) => files::recall_sheet(recall, s),
        (None, Some(list)) => files::action_sheet(l, list, s),
        (None, None) => s,
    }
}

/// `source` as a row: its tile, its name, and under it what says more (the old right-aligned
/// kind when nothing does).
fn item<'a>(l: &'a Launcher, index: usize, source: Source, glyphs: &mut dyn GlyphCheck) -> Item<'a> {
    if let Source::File(file) = source {
        return files::file_item(l, index, file);
    }
    let apps = l.catalog.as_ref().map_or(&[][..], |c| &c.apps[..]);
    let commands = l.catalog.as_ref().map_or(&[][..], |c| &c.commands[..]);
    let mut note = None;
    let mut name_style = Style::NORMAL;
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
        Source::Line(i) => {
            let (title, about) = l.line_columns(i);
            (None, Cow::Borrowed(title), Some(Cow::Borrowed(about)).filter(|a| !a.is_empty()))
        }
        Source::Entry(i) => match l.entries.as_ref().and_then(|e| e.items.get(i)) {
            Some(e) => (tile(COMMAND_ICON, source), Cow::Borrowed(&e.entry[..]), e.path.as_deref().map(Cow::Borrowed)),
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Calc => (tile(CALC_ICON, source), Cow::Owned(calc_text(l)), Some("calculator".into())),
        Source::Timer => (tile(TIMER, source), Cow::Owned(timer_text(l)), Some("timer".into())),
        Source::Search => {
            let label = match resolve_search(&l.config.search, &l.config.search_shortcuts, typed(l)) {
                Some((Some(key), _, query)) => format!("Search {key}: {query}"),
                Some((None, _, query)) => format!("Search the web: {query}"),
                None => format!("Search the web: {}", typed(l)),
            };
            (tile(SEARCH_ICON, source), Cow::Owned(label), Some("web".into()))
        }
        Source::Symbol(row) => symbol_item(row, (&mut note, &mut name_style), glyphs),
        Source::Shell => (tile(COMMAND_ICON, source), Cow::Owned(format!("Run in a shell: {}", typed(l))), Some("shell".into())),
        // A history row is one line: a pin before a pinned copy, what its first line leaves out at
        // the right.
        Source::Clip(i) => match l.clips.get(i) {
            Some(c) => {
                let name = if c.pinned { Cow::Owned(format!("{PIN_ICON} {}", c.first)) } else { Cow::Borrowed(&c.first[..]) };
                note = Some(more_lines(c.more_lines)).filter(|n| !n.is_empty()).map(Cow::Owned);
                (None, name, None)
            }
            None => (None, Cow::Borrowed(""), None),
        },
        Source::ClipClear => {
            note = Some("pins kept".into());
            if l.clear_question() {
                name_style = Style::WARN;
                (None, "Clear? ⏎".into(), None)
            } else {
                (None, "Clear history".into(), None)
            }
        }
        Source::Proc(i) => proc_item(l, i, (&mut note, &mut name_style)),
        // Drawn by `files::file_item`, above.
        Source::File(_) => (None, Cow::Borrowed(""), None),
        Source::Snippet(i) => match l.snippets.get(i) {
            Some(s) => {
                let preview = alpheus_launcher_kit::snippets::first_line_preview(&alpheus_launcher_kit::snippets::expand_preview(&s.text));
                let desc = if s.key.is_empty() {
                    preview
                } else if preview.is_empty() {
                    format!(";{}", s.key)
                } else {
                    format!(";{} · {preview}", s.key)
                };
                (tile(SNIPPET_ICON, source), Cow::Borrowed(&s.name[..]), Some(Cow::Owned(desc)))
            }
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Tool(i) => match l.tool_rows().get(i) {
            Some(r) => {
                // A tile needs a second line: a root entry (no category) says "tool", as the
                // other sources say their kind.
                let category = match &r.trail {
                    ToolTrail::Category(c) if !c.is_empty() => Some(Cow::Borrowed(&c[..])),
                    _ => r.icon.map(|_| "tool".into()),
                };
                (r.icon.and_then(|g| tile(g, source)), Cow::Borrowed(&r.text[..]), category)
            }
            None => (None, Cow::Borrowed(""), None),
        },
    };
    if matches!(source, Source::Calc) && matches!(l.calc, Some(Err(_))) {
        name_style = Style::ERROR;
    }
    Item {
        tile,
        name,
        name_style,
        marks: l.row_marks(index),
        description,
        path: false,
        tall: false,
        trail: Trail { note, ..Trail::default() },
    }
}

/// The timer row's words: `Start timer: 15m — tea`.
fn timer_text(l: &Launcher) -> String {
    let Some(ask) = &l.timer else { return String::new() };
    let length = duration_text(ask.secs);
    if ask.label.is_empty() { format!("Start timer: {length}") } else { format!("Start timer: {length} \u{2014} {}", ask.label) }
}

/// What the `?`, `$` prefix's row was typed after it.
fn typed(l: &Launcher) -> &str {
    l.prefixed().map_or("", |(_, t)| t)
}

/// The card of the selected `source`: what it is, then what Enter and the other keys do with it.
pub(super) fn card(l: &Launcher, source: Source) -> Option<Card<'_>> {
    let mut c = Card::bare();
    match source {
        Source::App(i) => app_card(l, source, &mut c, i)?,
        Source::Window(i) => window_card(l, source, &mut c, i)?,
        Source::Command(i) => command_card(l, source, &mut c, i)?,
        Source::Entry(i) => {
            let e = l.entries.as_ref()?.items.get(i)?;
            c.tile = tile(COMMAND_ICON, source);
            c.title = Cow::Borrowed(&e.entry);
            c.lines.extend(e.path.as_deref().map(|p| muted(p.into())));
            c.actions.push(act("Run", &["⏎"]));
        }
        Source::Calc => calc_card(l, source, &mut c),
        Source::Timer => {
            c.tile = tile(TIMER, source);
            c.title = Cow::Owned(timer_text(l));
            c.actions.push(act("Start", &["⏎"]));
        }
        Source::Search => {
            let text = typed(l);
            let (title, url) = if let Some((_, template, query)) = resolve_search(&l.config.search, &l.config.search_shortcuts, text) {
                (query, search_url(template, query))
            } else {
                (text, search_url(&l.config.search, text))
            };
            c.tile = tile(SEARCH_ICON, source);
            c.title = Cow::Borrowed(title);
            c.lines.push(muted(url.into()));
            c.actions.push(act("Search", &["⏎"]));
        }
        Source::Symbol(row) => {
            let shown = symbols::lookup::shown(row)?;
            c.title = Cow::Borrowed(shown.name);
            c.lines.push((Cow::Borrowed(shown.symbol), Style::NORMAL));
            c.actions = row_actions(l, source).into_iter().map(files::card_action).collect();
        }
        Source::Shell => {
            c.tile = tile(COMMAND_ICON, source);
            c.title = Cow::Borrowed(typed(l));
            c.actions.push(act("Run in background", &["⏎"]));
            c.actions.push(act("Run in terminal", &["Ctrl", "⏎"]));
        }
        Source::Clip(_) | Source::ClipClear => clip_card(l, source, &mut c)?,
        Source::Tool(i) => tool_card(l, &mut c, i)?,
        Source::Proc(i) => proc_card(l, &mut c, i)?,
        Source::Snippet(i) => snippet_card(l, source, &mut c, i)?,
        Source::File(i) => return if l.preview().is_some() { files::preview_card(l, i) } else { files::file_card(l, i) },
        // A script's line has a card with `--columns` alone: without, it has nothing to add.
        Source::Line(i) if l.columns => {
            let (title, about) = l.line_columns(i);
            c.title = Cow::Borrowed(title);
            c.description = Some(about).filter(|a| !a.is_empty());
            c.whole = true;
            c.actions.push(act("Choose", &["⏎"]));
        }
        Source::Line(_) => return None,
    }
    // Nothing to say beyond the title: no card.
    Some(c).filter(|c| !c.lines.is_empty() || c.description.is_some() || !c.actions.is_empty())
}
