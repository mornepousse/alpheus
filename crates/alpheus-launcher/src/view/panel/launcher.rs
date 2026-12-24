//! The launcher's modes (All, Apps, Windows, Commands and the prefixes' rows) read as a `Sheet`:
//! a tab per mode, a tile in a hue per source, the name over what says more about it, the
//! selected row's card with its actions, the footer's keys.
//!
//! See: docs/features/launcher.md ("How it is built").

use super::{ITEM_SEPARATOR, files, hit_sheet, pane_lines, render_sheet};
use crate::files::action_row::row_actions;
use crate::matching::mode::Mode;
use crate::matching::program::{command_path, exec_program};
use crate::matching::source::Source;
use crate::prefix::{self, Prefix, search_url};
use crate::state::launcher::Launcher;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::trail::Trail as ToolTrail;
use crate::view::box_layout::BoxLayout;
use crate::view::click::Click;
use crate::view::glyph_check::{AllDrawn, GlyphCheck};
use crate::view::hints::Hint;
use crate::view::icons::{CALC_ICON, COMMAND_ICON, PIN_ICON, SEARCH_ICON};
use crate::view::rows::{calc_text, memory_text, more_lines, window_title};
use crate::view::sheet::Sheet;
use crate::view::sheet::card::Card;
use crate::view::sheet::card_action::CardAction;
use crate::view::sheet::field::Field;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::icons;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_launcher_kit::processes::sig::Sig;
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::symbols::set::Set;
use alpheus_paint::glyphs::shaped_glyph::is_ignorable;
use std::borrow::Cow;

const OPEN_HINTS: [Hint; 3] = [(&["⏎"], "Open"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const FOCUS_HINTS: [Hint; 3] = [(&["⏎"], "Focus"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const RUN_HINTS: [Hint; 3] = [(&["⏎"], "Run"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
// Where Ctrl+Enter differs from Enter, the footer says how (choose/mod.rs, `secondary`).
const DETACH_HINTS: [Hint; 4] = [(&["⏎"], "Run"), (&["Ctrl", "⏎"], "Detached"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const SHELL_HINTS: [Hint; 4] = [(&["⏎"], "Run"), (&["Ctrl", "⏎"], "In terminal"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const CALC_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Copy all"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const CALC_BARE_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Copy all"), (&["Esc"], "Close")];
const OPEN_ACTIONS_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["→"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const WEB_HINTS: [Hint; 3] = [(&["⏎"], "Search"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const MODE_CLOSE_HINTS: [Hint; 2] = [(&["Tab"], "Mode"), (&["Esc"], "Close")];
// The menus with no modes row.
const CHOOSE_HINTS: [Hint; 2] = [(&["⏎"], "Choose"), (&["Esc"], "Cancel")];
const SWITCH_HINTS: [Hint; 3] = [(&["⏎"], "Focus"), (&["Tab"], "Next"), (&["Esc"], "Close")];
/// With Quick Look on, Esc closes the preview first: it goes back to the list.
const PREVIEW_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Back")];
const OPEN_LIST_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_LIST_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_BARE_LIST_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Ctrl", "K"], "Actions"), (&["Esc"], "Close")];
const COPY_BARE_HINTS: [Hint; 2] = [(&["⏎"], "Copy"), (&["Esc"], "Close")];
const CLIP_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Pin"), (&["Del"], "Forget"), (&["Esc"], "Close")];
const PROC_HINTS: [Hint; 3] = [(&["⏎"], "Quit"), (&["Ctrl", "⏎"], "Force kill"), (&["Esc"], "Close")];
/// A force kill asked: Enter again does it, any other key cancels.
const PROC_ASK_HINTS: [Hint; 2] = [(&["⏎"], "Force kill"), (&["Any key"], "Cancel")];
const CLOSE_HINTS: [Hint; 1] = [(&["Esc"], "Close")];
/// The glyph of an app's or a window's tile when no loaded face has its own.
const FALLBACK: char = icons::GENERIC;
/// The history mode's empty input line (a bare `"` in All lists everything instead).
const CLIPBOARD_PLACEHOLDER: &str = "type to filter the clipboard history";
/// The kill list's empty input line.
const PROCESSES_PLACEHOLDER: &str = "type to filter the processes";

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
        Mode::Script if l.entries.is_none() => 1,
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
        Source::Calc | Source::Search | Source::Symbol(_) => Tint::Hue(Hue::Green),
        Source::File(_) => Tint::Hue(Hue::Cyan),
        _ => Tint::Accent,
    }
}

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

/// The All mode's empty field: each prefix that works, as configured, then the calculator, so the
/// prefixes are found without reading the docs (docs/features/launcher.md, "What the box says").
fn prefix_placeholder(l: &Launcher) -> String {
    let p = &l.config.prefixes;
    let items = [
        l.config.search_enabled().then(|| "? web".to_string()),
        Some(": symbols".to_string()),
        (!p.tools.is_empty()).then(|| format!("{} tools", p.tools.trim_end())),
        (!p.files.is_empty() && l.config.files.recent_files > 0).then(|| format!("{} files", p.files.trim_end())),
        Some("$ shell".to_string()),
        l.clipboard_claimed().then(|| "\" clipboard".to_string()),
        Some(format!("{} commands", p.commands.trim_end())),
        Some("2+2 maths".to_string()),
    ];
    items.into_iter().flatten().collect::<Vec<_>>().join(ITEM_SEPARATOR)
}

/// The footer's keys: what Enter does with the selected row, then the keys around it.
pub(super) fn hints(l: &Launcher) -> &'static [Hint] {
    let tabs = l.has_modes();
    let copies = !l.config.copy.is_empty();
    let source = l.selected_hit().map(|h| h.source);
    // Ctrl+K lists what a file or a symbol can do, when it can do anything.
    let listed = source.is_some_and(|s| !row_actions(l, s).is_empty());
    match (l.mode, source) {
        (_, Some(Source::File(_))) if listed && tabs && l.preview.as_ref().is_some_and(|p| p.on) => &PREVIEW_HINTS,
        (_, Some(Source::File(_))) if listed && tabs => &OPEN_LIST_HINTS,
        (_, Some(Source::Symbol(_))) if listed && copies => {
            if tabs {
                &COPY_LIST_HINTS
            } else {
                &COPY_BARE_LIST_HINTS
            }
        }
        (Mode::Processes, _) if l.proc_question() => &PROC_ASK_HINTS,
        (Mode::Processes, Some(_)) => &PROC_HINTS,
        (_, Some(Source::Clip(_))) => &CLIP_HINTS,
        (Mode::Script, Some(_)) => &CHOOSE_HINTS,
        // Enter picks the text typed when no line matches.
        (Mode::Script, None) if !l.query.is_empty() => &CHOOSE_HINTS,
        (_, Some(Source::Window(_))) if l.is_switcher() => &SWITCH_HINTS,
        (_, Some(Source::Window(_))) => &FOCUS_HINTS,
        (Mode::Commands, Some(Source::Command(_) | Source::Shell)) => &DETACH_HINTS,
        (_, Some(Source::Shell)) => &SHELL_HINTS,
        (_, Some(Source::Command(_))) => &RUN_HINTS,
        (_, Some(Source::Calc)) if copies => {
            if tabs {
                &CALC_HINTS
            } else {
                &CALC_BARE_HINTS
            }
        }
        (_, Some(Source::Symbol(_))) if copies => {
            if tabs {
                &COPY_HINTS
            } else {
                &COPY_BARE_HINTS
            }
        }
        (_, Some(Source::Search)) => &WEB_HINTS,
        (_, Some(Source::App(i))) if tabs && has_actions(l, i) => &OPEN_ACTIONS_HINTS,
        (_, Some(_)) if tabs => &OPEN_HINTS,
        _ if tabs => &MODE_CLOSE_HINTS,
        _ => &CLOSE_HINTS,
    }
}

fn has_actions(l: &Launcher, app: usize) -> bool {
    l.catalog.as_ref().and_then(|c| c.apps.get(app)).is_some_and(|e| !e.actions.is_empty())
}

/// What the empty list says: one line per mode, as the list view did; nothing under `--password`
/// (there is no list to be empty).
pub(super) fn empty(l: &Launcher) -> &'static str {
    if l.password {
        return "";
    }
    match l.mode {
        _ if let Some((p, text)) = l.prefixed() => {
            if text.is_empty() {
                prefix::hint(p)
            } else {
                "no match"
            }
        }
        Mode::All
            if l.query.trim() == "\""
                && let Some(off) = prefix::off_hint(l.clipboard) =>
        {
            off
        }
        Mode::Calc => "type an expression",
        Mode::Clipboard if l.query.trim().is_empty() => prefix::hint(Prefix::Clipboard),
        Mode::Processes if l.procs.is_empty() => "no process",
        Mode::Files if l.recent.as_ref().is_some_and(Vec::is_empty) && l.query.trim().is_empty() => "no recent files · GTK apps list them",
        Mode::Files if l.recent.is_none() => "scanning…",
        _ if l.is_switcher() => "no window open",
        _ if l.catalog.is_none() && !l.is_script() => "scanning…",
        _ => "no match",
    }
}

/// What a symbol row says it is.
fn set_label(set: Set) -> &'static str {
    match set {
        Set::Emoji => "emoji",
        Set::Unicode => "symbol",
        Set::Nerd => "nerd font",
    }
}

/// A symbol row: no tile, the symbol then the name in the language that matched (laid out so that
/// the names of narrow and wide symbols start in one column), what it is, and for a Unicode symbol
/// its code point in `note`. A symbol the fonts lack dims its name and shows its first code point
/// whatever its set, then ` …` when it has more.
fn symbol_item<'a>(
    row: Row,
    (note, name_style): (&mut Option<Cow<'a, str>>, &mut Style),
    glyphs: &mut dyn GlyphCheck,
) -> (Option<Tile>, Cow<'a, str>, Option<Cow<'a, str>>) {
    let Some(l) = symbols::lookup::shown(row) else { return (None, Cow::Borrowed(""), None) };
    let gap = if text_width(l.symbol) >= 2 { "  " } else { "   " };
    let missing = !glyphs.has_glyphs(l.symbol);
    if row.set != Set::Emoji || missing {
        // Variation selectors, joiners and skin tones are not code points of their own to show.
        let more = if l.symbol.chars().filter(|&c| !is_ignorable(c)).nth(1).is_some() { " …" } else { "" };
        let code = l.symbol.chars().next().map_or(0, u32::from);
        // A Nerd row names the icon set after its code point: the id's second segment (`nf-md-heart`).
        let icon_set = if row.set == Set::Nerd { l.name.split('-').nth(1).map(|s| format!(" {s}")) } else { None };
        *note = Some(Cow::Owned(format!("U+{code:04X}{more}{}", icon_set.unwrap_or_default())));
    }
    if missing {
        *name_style = Style::MUTED;
    }
    (None, Cow::Owned(format!("{}{gap}{}", l.symbol, l.name)), Some(set_label(row.set).into()))
}

/// A kill-list row: the name over the pid and memory; the question, or the mark of a signal sent.
fn proc_item<'a>(
    l: &'a Launcher,
    i: usize,
    (note, name_style): (&mut Option<Cow<'a, str>>, &mut Style),
) -> (Option<Tile>, Cow<'a, str>, Option<Cow<'a, str>>) {
    match l.procs.get(i) {
        Some(p) if l.proc_question_key() == Some((p.pid, p.start)) => {
            *name_style = Style::WARN;
            (None, Cow::Owned(format!("Force kill {}? Enter again", p.name)), None)
        }
        Some(p) => {
            // A process that was sent a signal stays listed, dim, until the next read.
            if let Some(sig) = l.proc_mark(p.pid) {
                *name_style = Style::MUTED;
                *note = Some(if sig == Sig::Kill { "killed" } else { "asked to quit" }.into());
            }
            (None, Cow::Borrowed(&p.name[..]), Some(Cow::Owned(format!("{} · {}", p.pid, memory_text(p.rss_kb)))))
        }
        None => (None, Cow::Borrowed(""), None),
    }
}

/// `source` as a row: its tile, its name, and under it what says more (the old right-aligned
/// kind when nothing does).
fn item<'a>(l: &'a Launcher, index: usize, source: Source, glyphs: &mut dyn GlyphCheck) -> Item<'a> {
    if let Source::File(file) = source {
        return files::file_item(l, index, file);
    }
    let apps = l.catalog.as_ref().map(|c| &c.apps[..]).unwrap_or(&[]);
    let commands = l.catalog.as_ref().map(|c| &c.commands[..]).unwrap_or(&[]);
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
        Source::Line(i) => (None, Cow::Borrowed(l.lines.get(i).map_or("", String::as_str)), None),
        Source::Entry(i) => match l.entries.as_ref().and_then(|e| e.items.get(i)) {
            Some(e) => (tile(COMMAND_ICON, source), Cow::Borrowed(&e.entry[..]), e.path.as_deref().map(Cow::Borrowed)),
            None => (None, Cow::Borrowed(""), None),
        },
        Source::Calc => (tile(CALC_ICON, source), Cow::Owned(calc_text(l)), Some("calculator".into())),
        Source::Search => (tile(SEARCH_ICON, source), Cow::Owned(format!("Search the web: {}", typed(l))), Some("web".into())),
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

/// What the `?`, `$` prefix's row was typed after it.
fn typed(l: &Launcher) -> &str {
    l.prefixed().map_or("", |(_, t)| t)
}

fn muted(t: Cow<'_, str>) -> (Cow<'_, str>, Style) {
    (t, Style::MUTED)
}

fn act(label: &'static str, keys: &[&'static str]) -> CardAction<'static> {
    let key = |i: usize| keys.get(i).map(|k| Cow::Borrowed(*k));
    CardAction { label: Cow::Borrowed(label), keys: [key(0), key(1), key(2)] }
}

/// The card of a clipboard history row, or of its Clear row.
fn clip_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>) -> Option<()> {
    match source {
        Source::Clip(i) => {
            let clip = l.clips.get(i)?;
            c.title = Cow::Borrowed("Clipboard");
            c.description = Some(&clip.preview);
            c.actions.push(act("Copy", &["⏎"]));
            c.actions.push(act("Pin", &["Ctrl", "⏎"]));
            c.actions.push(act("Forget", &["Del"]));
        }
        _ => {
            c.title = Cow::Borrowed("Forget every copy");
            c.lines.push(muted("pinned ones stay".into()));
            c.actions.push(act("Clear", &["⏎"]));
        }
    }
    Some(())
}

/// The card of a selected `App` source.
fn app_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    let e = l.catalog.as_ref()?.apps.get(i)?;
    c.tile = tile(icons::glyph(&e.id), source);
    c.title = Cow::Borrowed(&e.name);
    c.lines.extend(e.generic_name.as_deref().map(|g| muted(g.into())));
    c.lines.extend(exec_program(&e.exec).map(|p| muted(format!("exec: {p}").into())));
    c.description = e.comment.as_deref();
    c.actions.push(act("Open", &["⏎"]));
    c.picked = (!e.actions.is_empty()).then(|| l.card_action());
    // Ctrl+Enter runs the first one (`Launcher::secondary`).
    c.actions.extend(e.actions.iter().enumerate().map(|(k, a)| CardAction {
        label: Cow::Borrowed(&a.name),
        keys: [(k == 0).then_some(Cow::Borrowed("Ctrl")), (k == 0).then_some(Cow::Borrowed("⏎")), None],
    }));
    Some(())
}

/// The card of a selected `Window` source.
fn window_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    let w = l.windows.get(i)?;
    c.tile = tile(icons::glyph(&w.class), source);
    c.title = Cow::Borrowed(window_title(w));
    c.lines.push(muted(Cow::Borrowed(&w.class[..])));
    c.lines.push(muted(format!("window · workspace {}", w.workspace).into()));
    c.actions.push(act("Focus", &["⏎"]));
    Some(())
}

/// The card of a selected `Command` source.
fn command_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    let name = l.catalog.as_ref()?.commands.get(i)?;
    c.tile = tile(COMMAND_ICON, source);
    c.title = Cow::Borrowed(name);
    let path = command_path(&l.path_dirs, name).map(|p| p.display().to_string()).unwrap_or_else(|| "command on $PATH".into());
    c.lines.push(muted(path.into()));
    c.actions.push(act("Run in terminal", &["⏎"]));
    c.actions.push(act("Run in background", &["Ctrl", "⏎"]));
    Some(())
}

/// The card of a selected `Calc` source.
fn calc_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>) -> Option<()> {
    c.tile = tile(CALC_ICON, source);
    c.title = Cow::Borrowed(l.query.trim());
    if l.calc.is_some() {
        c.lines.push((calc_text(l).into(), if matches!(l.calc, Some(Err(_))) { Style::ERROR } else { Style::NORMAL }));
    }
    if !l.config.copy.is_empty() {
        c.actions.push(act("Copy", &["⏎"]));
        c.actions.push(act("Copy expression", &["Ctrl", "⏎"]));
    }
    Some(())
}

/// The card of a selected `Tool` source.
fn tool_card<'a>(l: &'a Launcher, c: &mut Card<'a>, i: usize) -> Option<()> {
    let row = l.tool_rows().get(i)?;
    c.title = Cow::Borrowed(&row.text);
    if let ToolTrail::Category(cat) = &row.trail
        && !cat.is_empty()
    {
        c.lines.push(muted(Cow::Borrowed(cat)));
    }
    // A binding is shown, never run, and a dim tool with no place to turn it on only says why: no
    // key to tell.
    let placeless = match row.id {
        RowId::Entry(e) => l.tools().and_then(|t| t.catalog.entries.get(e)?.blocked.as_ref()).is_some_and(|b| b.tab().is_none()),
        _ => false,
    };
    if !matches!(row.id, RowId::Bind(_)) && !placeless {
        c.actions.push(act("Open", &["⏎"]));
    }
    Some(())
}

/// The card of a selected `Proc` source.
fn proc_card<'a>(l: &'a Launcher, c: &mut Card<'a>, i: usize) -> Option<()> {
    let p = l.procs.get(i)?;
    c.title = Cow::Borrowed(&p.name);
    c.lines.extend(Some(&p.cmdline).filter(|c| !c.is_empty()).map(|c| muted(Cow::Borrowed(&c[..]))));
    c.actions.push(act("Quit", &["⏎"]));
    c.actions.push(act("Force kill", &["Ctrl", "⏎"]));
    Some(())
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
        Source::Calc => calc_card(l, source, &mut c)?,
        Source::Search => {
            let text = typed(l);
            c.tile = tile(SEARCH_ICON, source);
            c.title = Cow::Borrowed(text);
            c.lines.push(muted(search_url(&l.config.search, text).into()));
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
        // A menu's line has neither a description nor an action: no card.
        Source::File(i) => return if l.preview().is_some() { files::preview_card(l, i) } else { files::file_card(l, i) },
        Source::Line(_) => return None,
    }
    // Nothing to say beyond the title: no card.
    Some(c).filter(|c| !c.lines.is_empty() || c.description.is_some() || !c.actions.is_empty())
}
