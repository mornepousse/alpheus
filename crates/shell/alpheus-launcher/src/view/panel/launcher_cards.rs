//! The card beside the selected row, one builder per source that has one.

use super::launcher::tile;
use crate::matching::program::{command_path, exec_program};
use crate::matching::source::Source;
use crate::state::launcher::Launcher;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::trail::Trail as ToolTrail;
use crate::view::icons::{CALC_ICON, COMMAND_ICON, SNIPPET_ICON};
use crate::view::rows::{calc_text, window_title};
use crate::view::sheet::card::Card;
use crate::view::sheet::card_action::CardAction;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::icons;
use std::borrow::Cow;

pub(super) fn muted(t: Cow<'_, str>) -> (Cow<'_, str>, Style) {
    (t, Style::MUTED)
}

pub(super) fn act(label: &'static str, keys: &[&'static str]) -> CardAction<'static> {
    let key = |i: usize| keys.get(i).map(|k| Cow::Borrowed(*k));
    CardAction { label: Cow::Borrowed(label), keys: [key(0), key(1), key(2)] }
}

/// The card of a clipboard history row, or of its Clear row.
pub(super) fn clip_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>) -> Option<()> {
    if let Source::Clip(i) = source {
        let clip = l.clips.get(i)?;
        c.title = Cow::Borrowed("Clipboard");
        c.description = Some(&clip.preview);
        c.whole = true;
        c.actions.push(act("Copy", &["⏎"]));
        c.actions.push(act("Pin", &["Ctrl", "⏎"]));
        c.actions.push(act("Forget", &["Del"]));
    } else {
        c.title = Cow::Borrowed("Forget every copy");
        c.lines.push(muted("pinned ones stay".into()));
        c.actions.push(act("Clear", &["⏎"]));
    }
    Some(())
}

/// The card of a selected `App` source.
pub(super) fn app_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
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
pub(super) fn window_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    let w = l.windows.get(i)?;
    c.tile = tile(icons::glyph(&w.class), source);
    c.title = Cow::Borrowed(window_title(w));
    c.lines.push(muted(Cow::Borrowed(&w.class[..])));
    c.lines.push(muted(format!("window · workspace {}", w.workspace).into()));
    c.actions.push(act("Focus", &["⏎"]));
    Some(())
}

/// The card of a selected `Command` source.
pub(super) fn command_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    let name = l.catalog.as_ref()?.commands.get(i)?;
    c.tile = tile(COMMAND_ICON, source);
    c.title = Cow::Borrowed(name);
    let path = command_path(&l.path_dirs, name).map_or_else(|| "command on $PATH".into(), |p| p.display().to_string());
    c.lines.push(muted(path.into()));
    c.actions.push(act("Run in terminal", &["⏎"]));
    c.actions.push(act("Run in background", &["Ctrl", "⏎"]));
    Some(())
}

/// The card of a selected `Calc` source.
pub(super) fn calc_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>) {
    c.tile = tile(CALC_ICON, source);
    c.title = Cow::Borrowed(l.query.trim());
    if l.calc.is_some() {
        c.lines.push((calc_text(l).into(), if matches!(l.calc, Some(Err(_))) { Style::ERROR } else { Style::NORMAL }));
    }
    if l.config.copy.is_some() {
        c.actions.push(act("Copy", &["⏎"]));
        c.actions.push(act("Copy expression", &["Ctrl", "⏎"]));
    }
}

/// The card of a selected `Tool` source.
pub(super) fn tool_card<'a>(l: &'a Launcher, c: &mut Card<'a>, i: usize) -> Option<()> {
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
pub(super) fn proc_card<'a>(l: &'a Launcher, c: &mut Card<'a>, i: usize) -> Option<()> {
    let p = l.procs.get(i)?;
    c.title = Cow::Borrowed(&p.name);
    c.lines.extend(Some(&p.cmdline).filter(|c| !c.is_empty()).map(|c| muted(Cow::Borrowed(&c[..]))));
    c.actions.push(act("Quit", &["⏎"]));
    c.actions.push(act("Force kill", &["Ctrl", "⏎"]));
    Some(())
}

/// The card of a selected `Snippet` source.
pub(super) fn snippet_card<'a>(l: &'a Launcher, source: Source, c: &mut Card<'a>, i: usize) -> Option<()> {
    const MAX_PREVIEW_LINES: usize = 4;
    let s = l.snippets.get(i)?;
    c.tile = tile(SNIPPET_ICON, source);
    c.title = Cow::Borrowed(&s.name);
    if !s.key.is_empty() {
        c.lines.push(muted(Cow::Owned(format!(";{}", s.key))));
    }
    let preview = alpheus_launcher_kit::snippets::expand_preview(&s.text);
    if preview.contains('\n') {
        let lines: Vec<&str> = preview.lines().collect();
        for line in lines.iter().take(MAX_PREVIEW_LINES) {
            c.lines.push((Cow::Owned(line.replace('\t', "    ")), Style::NORMAL));
        }
        if let Some(more) = lines.len().checked_sub(MAX_PREVIEW_LINES).filter(|&n| n > 0) {
            let word = if more == 1 { "line" } else { "lines" };
            c.lines.push(muted(Cow::Owned(format!("+{more} {word}"))));
        }
    } else if preview == s.text {
        c.description = Some(&s.text);
    } else {
        c.lines.push((Cow::Owned(preview.replace('\t', "    ")), Style::NORMAL));
    }
    if l.config.copy.is_some() {
        c.actions.push(act("Copy", &["⏎"]));
    }
    if l.config.type_argv.is_some() {
        c.actions.push(act("Type", &["Shift", "⏎"]));
    }
    Some(())
}
