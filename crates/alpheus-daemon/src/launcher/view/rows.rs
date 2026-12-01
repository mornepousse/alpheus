//! The box's rows: the modes row, the input row, and the result, process, tool and entry rows.

use super::*;

pub(super) fn modes_row(l: &Launcher, b: &BoxLayout, g: &mut Grid) {
    let end = b.pane_end();
    for (m, start, _) in mode_spans() {
        let style = if m == l.mode { Style::ACTIVE } else { Style::MUTED };
        g.write(start, end, &format!(" {} ", m.label()), style);
    }
}

/// What `--password` draws for each character typed.
const MASK: char = '•';

pub(super) fn input_row(l: &Launcher, b: &BoxLayout, g: &mut Grid) {
    let end = b.pane_end();
    let prompt = match (&l.prompt, l.is_script()) {
        (Some(p), true) => truncate(p, end.saturating_sub(1) / 2),
        // The Tools menu's prompt is its breadcrumb, cut from the left when too long.
        _ if l.mode == Mode::Tools => l.tools().map_or_else(|| PROMPT.to_string(), |t| tail(&t.breadcrumb(), end.saturating_sub(1) / 2)),
        _ => PROMPT.to_string(),
    };
    let mut x = g.write(2, end, &prompt, Style::BOLD_ACCENT);
    // fuzzel's prompts end with their own space ("Target: "): never a second one.
    if !prompt.ends_with(char::is_whitespace) {
        x = g.write(x, end, " ", Style::NORMAL);
    }
    // One cell kept for the cursor, one for the margin.
    let room = end.saturating_sub(x).saturating_sub(2);
    // `--password`: one dot per character, never the text itself.
    let shown = if l.password { tail(&MASK.to_string().repeat(l.query.chars().count()), room) } else { tail(&l.query, room) };
    x = g.write(x, end, &shown, Style::NORMAL);
    x = g.write(x, end, " ", Style::ACTIVE);
    if l.mode == Mode::Clipboard && l.query.is_empty() {
        g.write(x + 1, end, CLIPBOARD_PLACEHOLDER, Style::MUTED);
    }
    if l.mode == Mode::Processes && l.query.is_empty() {
        g.write(x + 1, end, PROCESSES_PLACEHOLDER, Style::MUTED);
    }
}

/// A window's title, or its class when the title is empty — or made only of
/// zero-width characters (a lone bidi mark, a combining mark with nothing to combine with):
/// `text_width` sees that as nothing to show, where `str::is_empty`/`trim` would not.
pub(super) fn window_title(w: &Toplevel) -> &str {
    if text_width(&w.title) == 0 { &w.class } else { &w.title }
}

/// (icon, name, kind) of a result.
fn describe(l: &Launcher, s: Source) -> (Option<char>, Cow<'_, str>, String) {
    let apps = l.catalog.as_ref().map(|c| &c.apps[..]).unwrap_or(&[]);
    let commands = l.catalog.as_ref().map(|c| &c.commands[..]).unwrap_or(&[]);
    match s {
        Source::App(i) => {
            let e = &apps[i];
            (Some(icons::glyph(&e.id)), e.name.clone().into(), e.generic_name.clone().unwrap_or_else(|| "application".into()))
        }
        Source::Window(i) => {
            let w = &l.windows[i];
            (Some(icons::glyph(&w.class)), window_title(w).into(), format!("window · {}", w.workspace))
        }
        Source::Command(i) => (Some(COMMAND_ICON), commands[i].as_str().into(), "command".into()),
        Source::Line(i) => (None, l.lines[i].as_str().into(), String::new()),
        Source::Calc => (Some(CALC_ICON), calc_text(l).into(), "calculator".into()),
        Source::Search => (Some(SEARCH_ICON), format!("Search the web: {}", l.prefixed().map_or("", |(_, t)| t)).into(), "web".into()),
        Source::Emoji(offset) => {
            let (emoji, name) = emoji::at(offset).unwrap_or_default();
            (None, format!("{emoji}  {name}").into(), "emoji".into())
        }
        Source::Shell => (Some(COMMAND_ICON), format!("Run in a shell: {}", l.prefixed().map_or("", |(_, t)| t)).into(), "shell".into()),
        Source::Clip(i) => match l.clips.get(i) {
            // Borrowed here; the list's `truncate` and the grid cells then make per-frame copies of
            // the visible rows' first lines that are freed unwiped — out of scope ("where practical"):
            // the model's own rows (`ClipRow`) are the ones wiped.
            Some(c) => (Some(if c.pinned { PIN_ICON } else { ' ' }), Cow::Borrowed(c.first.as_str()), more_lines(c.more_lines)),
            None => (None, Cow::Borrowed(""), String::new()),
        },
        Source::ClipClear => (None, "Clear history".into(), "pins kept".into()),
        // Reached only if the row vanished: `result_row` draws the real row.
        Source::Proc(i) => (None, l.procs.get(i).map_or("", |p| p.name.as_str()).into(), String::new()),
        // Reached only if the row vanished: `result_row` draws the real row.
        Source::Tool(i) => (None, l.tool_rows().get(i).map_or("", |r| r.text.as_str()).into(), String::new()),
        // Reached only if the entry vanished: `result_row` draws the real row.
        Source::Entry(i) => (None, l.entries.as_ref().and_then(|e| e.items.get(i)).map_or("", |e| e.entry.as_str()).into(), String::new()),
    }
}

/// A history row's dim tail: how many lines its first line leaves out.
pub(super) fn more_lines(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => "+1 line".into(),
        n => format!("+{n} lines"),
    }
}

/// The calculator row's text: `= 4 · 0x4 · 0b100`, or `error: division by zero`.
pub(super) fn calc_text(l: &Launcher) -> String {
    match &l.calc {
        Some(Ok(a)) => a.shown(),
        Some(Err(e)) => format!("error: {e}"),
        None => String::new(),
    }
}

pub(super) fn result_row(l: &Launcher, b: &BoxLayout, g: &mut Grid, index: usize) {
    // The kill list can have nothing selected (the selected process went from it).
    let selected = index == l.selected && !l.selection_lost();
    if let Source::Entry(i) = l.results[index].source
        && let Some(e) = l.entries.as_ref().and_then(|e| e.items.get(i))
    {
        entry_row(g, 1, b.pane_end(), &e.entry, e.path.as_deref(), selected);
        return;
    }
    if let Source::Tool(i) = l.results[index].source
        && let Some(row) = l.tool_rows().get(i)
    {
        // A choice right under its entry (or a sibling choice) in the search.
        let above = index.checked_sub(1).and_then(|p| l.results.get(p)).and_then(|h| match h.source {
            Source::Tool(j) => l.tool_rows().get(j),
            _ => None,
        });
        let grouped = l.mode == Mode::Tools
            && above.is_some_and(|a| matches!((a.id, row.id), (RowId::Entry(a) | RowId::Choice(a, _), RowId::Choice(e, _)) if a == e));
        // The Tools mode draws its selection as a band under the row (`render`).
        tool_row(l, b, g, i, grouped, selected && l.mode != Mode::Tools);
        return;
    }
    if let Source::Proc(i) = l.results[index].source
        && l.procs.get(i).is_some()
    {
        proc_row(l, b, g, i, selected);
        return;
    }
    let (icon, name, kind) = describe(l, l.results[index].source);
    if matches!(l.results[index].source, Source::ClipClear) && l.clear_question() {
        let row = Row { icon: None, icon_style: Style::ACCENT, text: "Clear? ⏎", right: "", style: Style::WARN, selected };
        list::row(g, 1, b.pane_end(), &row);
        return;
    }
    let failed = matches!(l.results[index].source, Source::Calc) && matches!(l.calc, Some(Err(_)));
    let row = Row {
        icon,
        icon_style: Style::ACCENT,
        text: &name,
        right: &kind,
        style: if failed { Style::ERROR } else { Style::NORMAL },
        selected,
    };
    list::row(g, 1, b.pane_end(), &row);
}

/// A process's memory as a short word: `148 MB`, `1.2 GB`, `640 KB`.
pub(super) fn memory_text(kb: u64) -> String {
    match kb {
        0..1024 => format!("{kb} KB"),
        1024..1_048_576 => format!("{} MB", kb / 1024),
        _ => format!("{:.1} GB", kb as f64 / 1_048_576.0),
    }
}

/// A kill-list row: the name, the command line dim after it, and at the right edge the pid, the CPU
/// (`-` before the second sample) and the memory. While its force kill is asked, the row says so in warn.
fn proc_row(l: &Launcher, b: &BoxLayout, g: &mut Grid, i: usize, selected: bool) {
    let Some(p) = l.procs.get(i) else { return };
    let end = b.pane_end();
    if l.proc_question_key() == Some((p.pid, p.start)) {
        let text = format!("Force kill {}? Enter again", p.name);
        list::row(g, 1, end, &Row { icon: None, icon_style: Style::ACCENT, text: &text, right: "", style: Style::WARN, selected });
        return;
    }
    // A process that was sent a signal stays listed, dim, with what it was sent, until the next read.
    if let Some(sig) = l.proc_mark(p.pid) {
        let right = if sig == Sig::Kill { "killed" } else { "asked to quit" };
        list::row(g, 1, end, &Row { icon: None, icon_style: Style::ACCENT, text: &p.name, right, style: Style::MUTED, selected });
        return;
    }
    let cpu = match p.cpu_pct {
        Some(c) => format!("{c:.1} %"),
        None => "-".to_string(),
    };
    let stats = format!("{:>7}  {cpu:>6}  {:>6}", p.pid, memory_text(p.rss_kb));
    let stats_width = text_width(&stats);
    let pick = |s: Style| if selected { Style::SELECTED } else { s };
    if selected {
        g.write(1, end, &" ".repeat(usize::from(end.saturating_sub(1))), Style::SELECTED);
    }
    // The stats first, from the right; the name and the command line take what is left.
    let stats_at = end.saturating_sub(stats_width + 1);
    let stop = stats_at.saturating_sub(1);
    let x = 2;
    let x = g.write(x, stop, &truncate(&p.name, stop.saturating_sub(x)), pick(Style::NORMAL));
    if stop.saturating_sub(x) > 3 && !p.cmdline.is_empty() {
        let x = g.write(x, stop, "  ", pick(Style::NORMAL));
        g.write(x, stop, &truncate(&p.cmdline, stop.saturating_sub(x)), pick(Style::MUTED));
    }
    if stats_at > 2 {
        g.write(stats_at, end, &stats, pick(Style::MUTED));
    }
}

/// A Tools row: `<icon> <text>` (the icon in its category's hue) and its trail at the right edge:
/// ` ›` dim, the quick panel's switch, or, in a flat search, the category dim at the right (a
/// choice `grouped` under its entry leaves its glyph cell blank). A pending question replaces the
/// text with `<name>? ⏎` in the urgent tint.
pub(super) fn tool_row(l: &Launcher, b: &BoxLayout, g: &mut Grid, i: usize, grouped: bool, selected: bool) {
    let (Some(t), Some(row)) = (l.tools(), l.tool_rows().get(i)) else { return };
    // The restyle is the Tools mode's: a tool row in All keeps the accent and no glyph in its
    // flat form (`entry_row`), and no blank column inside the frame.
    let tools = l.mode == Mode::Tools;
    let (start, end) = if tools { (1 + TOOLS_INSET, b.pane_end().saturating_sub(TOOLS_INSET)) } else { (1, b.pane_end()) };
    let icon_style = if tools { row_hue(t, row.id) } else { Style::ACCENT };
    let icon = if grouped { row.icon.map(|_| ' ') } else { row.icon };
    if t.asking(row.id) {
        let text = t.question_text(row);
        let style = if tools { Style::URGENT } else { Style::WARN };
        list::row(g, start, end, &Row { icon, icon_style, text: &text, right: "", style, selected });
        return;
    }
    match &row.trail {
        Trail::Category(category) if !tools => {
            entry_row(g, 1, end, &row.text, (!category.is_empty()).then_some(category.as_str()), selected);
        }
        Trail::Category(category) => {
            list::row(g, start, end, &Row { icon, icon_style, text: &row.text, right: category, style: Style::NORMAL, selected });
        }
        Trail::None | Trail::Chevron | Trail::Switch(_) => {
            let right = if row.trail == Trail::Chevron { "›" } else { "" };
            // A switch is drawn over the row's right edge: the name is cut before it, ellipsis
            // included, with one blank cell between.
            let (switch, shown) = match row.trail {
                Trail::Switch(on) => {
                    let (text, style) = quick::switch(Some(on));
                    (
                        Some((text, style)),
                        truncate(&row.text, end.saturating_sub(start + text_width(text) + 3 + 2 * u16::from(row.icon.is_some()))),
                    )
                }
                _ => (None, row.text.clone()),
            };
            list::row(g, start, end, &Row { icon, icon_style, text: &shown, right, style: Style::NORMAL, selected });
            if let Some((text, style)) = switch {
                g.write(end.saturating_sub(text_width(text) + 1), end, text, style);
            }
        }
    }
}

/// The style of a Tools row's glyph: its category's hue, the accent for a root entry.
fn row_hue(t: &ToolsState, id: RowId) -> Style {
    let category = match id {
        RowId::Category(c) => Some(c),
        RowId::Entry(e) | RowId::Choice(e, _) | RowId::Prompt(e) => t.catalog.entries.get(e).and_then(|e| e.category),
        RowId::Bind(_) => None,
    };
    category_hue(t, category)
}

/// A category's hue as a style, the accent without one (a root entry, or a category with no hue).
pub(super) fn category_hue(t: &ToolsState, category: Option<usize>) -> Style {
    category.and_then(|c| t.catalog.categories.get(c)).and_then(|c| c.hue).map_or(Style::ACCENT, Style::hue)
}

/// Whether Enter on the entry opens a level (its choices, the text it asks for, or the
/// Keybindings level).
pub(super) fn opens_level(e: &Entry) -> bool {
    !matches!(e.choices, Choices::None)
        || e.ask.is_some()
        || matches!(e.kind, EntryKind::Builtin(b) if BUILTINS.get(b).is_some_and(|b| b.action == BuiltinAction::Binds))
}

/// A command-source entry: the entry, then its path dimmed two cells after it,
/// cut to fit; no glyph, nothing right-aligned. Selected: SELECTED across the span, the path
/// included, as `list::row` draws its secondary text.
pub(super) fn entry_row(g: &mut Grid, start: u16, end: u16, entry: &str, path: Option<&str>, selected: bool) {
    let pick = |s: Style| if selected { Style::SELECTED } else { s };
    if selected {
        g.write(start, end, &" ".repeat(usize::from(end.saturating_sub(start))), Style::SELECTED);
    }
    let stop = end.saturating_sub(1);
    let x = start + 1;
    let x = g.write(x, stop, &truncate(entry, stop.saturating_sub(x)), pick(Style::NORMAL));
    if let Some(path) = path
        && stop.saturating_sub(x) > 2
    {
        let x = g.write(x, stop, "  ", pick(Style::NORMAL));
        g.write(x, stop, &truncate(path, stop.saturating_sub(x)), pick(Style::MUTED));
    }
}

#[cfg(test)]
mod tests;
