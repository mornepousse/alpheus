//! The box's rows: the modes row, the input row, and the result, process, tool and entry rows.

use crate::matching::source::Source;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::row::{self, Row};
use alpheus_compositor::state::toplevel::Toplevel;

use crate::state::launcher::Launcher;

use crate::tools::nav::ToolsState;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::trail::Trail;

use crate::view::box_layout::{BoxLayout, TOOLS_INSET};

/// A window's title, or its class when the title is empty — or made only of
/// zero-width characters (a lone bidi mark, a combining mark with nothing to combine with):
/// `text_width` sees that as nothing to show, where `str::is_empty`/`trim` would not.
pub(crate) fn window_title(w: &Toplevel) -> &str {
    if text_width(&w.title) == 0 { &w.class } else { &w.title }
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

/// Result `index` of the Tools mode's list: a tool row, a choice right under its entry grouped
/// with it. The mode draws its selection as a band under the row (`render`).
pub(super) fn result_row(l: &Launcher, b: &BoxLayout, g: &mut Grid, index: usize) {
    if let Source::Tool(i) = l.results[index].source
        && let Some(row) = l.tool_rows().get(i)
    {
        // A choice right under its entry (or a sibling choice) in the search.
        let above = index.checked_sub(1).and_then(|p| l.results.get(p)).and_then(|h| match h.source {
            Source::Tool(j) => l.tool_rows().get(j),
            _ => None,
        });
        let grouped =
            above.is_some_and(|a| matches!((a.id, row.id), (RowId::Entry(a) | RowId::Choice(a, _), RowId::Choice(e, _)) if a == e));
        tool_row(l, b, g, i, grouped, false);
    }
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
/// A Tools row: `<icon> <text>` (the icon in its category's hue) and its trail at the right edge:
/// ` ›` dim, the quick panel's switch, or, in a flat search, the category dim at the right (a
/// choice `grouped` under its entry leaves its glyph cell blank). A pending question replaces the
/// text with `<name>? ⏎` in the urgent tint.
pub(super) fn tool_row(l: &Launcher, b: &BoxLayout, g: &mut Grid, i: usize, grouped: bool, selected: bool) {
    let (Some(t), Some(row)) = (l.tools(), l.tool_rows().get(i)) else { return };
    let (start, end) = (1 + TOOLS_INSET, b.pane_end().saturating_sub(TOOLS_INSET));
    let icon_style = row_hue(t, row.id);
    let icon = if grouped { row.icon.map(|_| ' ') } else { row.icon };
    if t.asking(row.id) {
        let text = t.question_text(row);
        row::row(g, start, end, &Row { icon, icon_style, text: &text, right: "", style: Style::URGENT, selected });
        return;
    }
    match &row.trail {
        Trail::Category(category) => {
            row::row(g, start, end, &Row { icon, icon_style, text: &row.text, right: category, style: Style::NORMAL, selected });
        }
        Trail::None | Trail::Chevron | Trail::Switch(_) => {
            let right = if row.trail == Trail::Chevron { "›" } else { "" };
            // A switch is drawn over the row's right edge: the name is cut before it, ellipsis
            // included, with one blank cell between.
            let (switch, shown) = match row.trail {
                Trail::Switch(on) => {
                    let (text, style) = alpheus_bar::widgets::switch::switch(Some(on));
                    (
                        Some((text, style)),
                        truncate(&row.text, end.saturating_sub(start + text_width(text) + 3 + 2 * u16::from(row.icon.is_some()))),
                    )
                }
                _ => (None, row.text.clone()),
            };
            row::row(g, start, end, &Row { icon, icon_style, text: &shown, right, style: Style::NORMAL, selected });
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
