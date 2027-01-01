//! Pure 2-pane notebook sidebar rendering and hit-testing: global search box, smart filter pills
//! (`All`, `★`, `☑`, `#tag`), and two-line note cards with pin, checklist count, and preview.
//!
//! Never: panic, log, touch the disk, or name `Tabs`.
//! See: docs/features/notes.md

use crate::edit::sidebar::{SidebarState, SmartFilter, filter_pills, filtered_indices};
use crate::tabs::tab::Tab;
use alpheus_bar::layout::grid::{self, Grid, hue::Hue, style::Style, truncate::truncate};

/// Width in cells of the sidebar pane in notebook mode.
pub const SIDEBAR_COLUMNS: u16 = 28;
/// Minimum output width in cells required to show the 2-pane notebook layout.
pub const MIN_SIDEBAR_OUTPUT: u16 = 72;
/// Target total columns in 2-pane notebook mode.
pub const NOTEBOOK_COLUMNS: u16 = 96;
/// Target text rows in 2-pane notebook mode.
pub const NOTEBOOK_TEXT_ROWS: u16 = 20;

/// Geometry of the sidebar pane in ring coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarRect {
    pub left: u16,
    pub width: u16,
    pub title_row: u16,
    pub text_top: u16,
    pub text_rows: u16,
    /// When screen sharing is active, hide non-current note previews/tags.
    pub redact_previews: bool,
}

/// Interactive target hit by a left click inside the sidebar pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarHit {
    Search,
    Filter(SmartFilter),
    Note(usize),
}

/// Horizontal spans of each smart filter pill that fits on the filter row.
pub fn pill_spans(tabs: &[Tab], left: u16, right: u16) -> Vec<(u16, u16, SmartFilter)> {
    let mut out = Vec::new();
    let mut x = left;
    for pill in filter_pills(tabs) {
        let text = pill.label();
        let w = grid::text_width(&text);
        if x.saturating_add(w) > right {
            break;
        }
        out.push((x, x.saturating_add(w), pill));
        x = x.saturating_add(w).saturating_add(1);
    }
    out
}

/// Renders the sidebar pane and its vertical separator into `rows`.
pub fn draw_sidebar(rows: &mut [Grid], tabs: &[Tab], current: usize, sidebar: &SidebarState, rect: SidebarRect) {
    let left = rect.left;
    let right = left.saturating_add(rect.width);
    let sep_col = right;
    let help_row = rect.text_top.saturating_add(rect.text_rows).saturating_add(1);

    // Vertical divider between sidebar and editor from title row through the last text row.
    for r in rect.title_row..help_row.saturating_sub(1) {
        if let Some(g) = rows.get_mut(usize::from(r)) {
            g.write(sep_col, sep_col.saturating_add(1), "│", Style::MUTED);
        }
    }

    // Search row on `title_row`.
    if let Some(g) = rows.get_mut(usize::from(rect.title_row)) {
        let icon_style = if sidebar.focused { Style::BOLD_ACCENT } else { Style::MUTED };
        let x = g.write(left, right, "⌕ ", icon_style);
        let avail = right.saturating_sub(x);
        if sidebar.query.is_empty() {
            if sidebar.focused {
                let cx = g.write(x, right, " ", Style::ACTIVE);
                g.write(cx, right, &truncate("search or #tag", right.saturating_sub(cx)), Style::MUTED);
            } else {
                g.write(x, right, &truncate("search or #tag", avail), Style::MUTED);
            }
        } else {
            let shown = truncate(&sidebar.query, avail.saturating_sub(u16::from(sidebar.focused)));
            let after = g.write(x, right, &shown, Style::NORMAL);
            if sidebar.focused && after < right {
                g.write(after, right, " ", Style::ACTIVE);
            }
        }
    }

    // Smart filter pills on `text_top`.
    if let Some(g) = rows.get_mut(usize::from(rect.text_top)) {
        for (start, end, pill) in pill_spans(tabs, left, right) {
            let active = pill == sidebar.filter;
            let style = if active { Style::BOLD_ACCENT } else { Style::MUTED };
            g.write(start, end, &pill.label(), style);
        }
    }

    // Subtle divider below filter pills on `text_top + 1`.
    if rect.text_rows >= 2
        && let Some(g) = rows.get_mut(usize::from(rect.text_top.saturating_add(1)))
    {
        let rule: String = std::iter::repeat_n('─', usize::from(rect.width)).collect();
        g.write(left, right, &rule, Style::MUTED);
    }

    // Note cards (2 rows each) starting at `text_top + 2`.
    let list_top = rect.text_top.saturating_add(2);
    let list_rows = rect.text_rows.saturating_sub(2);
    let slots = usize::from(list_rows / 2);
    let matches = filtered_indices(tabs, &sidebar.filter, &sidebar.query);

    if matches.is_empty() {
        if list_rows >= 1
            && let Some(g) = rows.get_mut(usize::from(list_top))
        {
            g.write(left, right, &truncate("  no matching notes", rect.width), Style::MUTED);
        }
        return;
    }

    let sel = sidebar.selected.min(matches.len().saturating_sub(1));
    let scroll = if slots == 0 || sel < slots { 0 } else { sel + 1 - slots };

    for (slot, &tab_idx) in matches.iter().skip(scroll).take(slots).enumerate() {
        let Some(tab) = tabs.get(tab_idx) else { continue };
        let vis_idx = scroll + slot;
        let is_selected = sidebar.focused && vis_idx == sel;
        let is_current = tab_idx == current;
        let r1 = list_top.saturating_add((slot * 2) as u16);
        let r2 = r1.saturating_add(1);

        // Row 1: marker + optional pin + title + optional right-aligned task count.
        if let Some(g) = rows.get_mut(usize::from(r1)) {
            if is_selected {
                let blank: String = std::iter::repeat_n(' ', usize::from(rect.width)).collect();
                g.write(left, right, &blank, Style::SELECTED);
            }
            let base = if is_selected {
                Style::SELECTED
            } else if tab.read_only {
                Style::WARN
            } else if is_current {
                Style::BOLD_ACCENT
            } else {
                Style::NORMAL
            };
            let marker = if is_current { "▸ " } else { "  " };
            let mut x = g.write(left, right, marker, base);
            if tab.pinned {
                let pin_style = if is_selected { Style::SELECTED } else { Style::ACCENT2 };
                x = g.write(x, right, "★", pin_style);
            }
            let total = tab.open_tasks.saturating_add(tab.done_tasks);
            let badge = if total > 0 { Some(format!("{}/{}", tab.done_tasks, total)) } else { None };
            let title_end = match &badge {
                Some(b) => {
                    let bw = grid::text_width(b);
                    let bcol = right.saturating_sub(bw);
                    if bcol > x.saturating_add(3) {
                        let bstyle = if is_selected {
                            Style::SELECTED
                        } else if tab.open_tasks == 0 {
                            Style::hue(Hue::Green)
                        } else {
                            Style::MUTED
                        };
                        g.write(bcol, right, b, bstyle);
                        bcol.saturating_sub(1)
                    } else {
                        right
                    }
                }
                None => right,
            };
            g.write(x, title_end, &truncate(&tab.name, title_end.saturating_sub(x)), base);
        }

        // Row 2: indented preview or tags summary (redacted for non-current notes while sharing).
        if let Some(g) = rows.get_mut(usize::from(r2)) {
            let sub_style = if is_selected { Style::SELECTED } else { Style::MUTED };
            if is_selected {
                let blank: String = std::iter::repeat_n(' ', usize::from(rect.width)).collect();
                g.write(left, right, &blank, Style::SELECTED);
            }
            let subtitle = if rect.redact_previews && !is_current { "hidden while sharing".to_string() } else { subtitle_of(tab) };
            let x = left.saturating_add(2);
            g.write(x, right, &truncate(&subtitle, right.saturating_sub(x)), sub_style);
        }
    }
}

/// One-line subtitle for a note card: preview text when present, else its `#tags`.
fn subtitle_of(tab: &Tab) -> String {
    if !tab.preview.is_empty() {
        return tab.preview.clone();
    }
    if tab.tags.is_empty() {
        return String::new();
    }
    tab.tags.iter().take(3).map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ")
}

/// Maps a left click at `(column, row)` in ring coordinates inside `rect` to a `SidebarHit`.
pub fn hit_sidebar(tabs: &[Tab], sidebar: &SidebarState, rect: SidebarRect, column: u16, row: u16) -> Option<SidebarHit> {
    let right = rect.left.saturating_add(rect.width);
    if column < rect.left || column >= right {
        return None;
    }
    if row == rect.title_row {
        return Some(SidebarHit::Search);
    }
    if row == rect.text_top {
        for (start, end, pill) in pill_spans(tabs, rect.left, right) {
            if column >= start && column < end {
                return Some(SidebarHit::Filter(pill));
            }
        }
        return None;
    }
    let list_top = rect.text_top.saturating_add(2);
    let list_rows = rect.text_rows.saturating_sub(2);
    if row < list_top || row >= list_top.saturating_add(list_rows) {
        return None;
    }
    let slots = usize::from(list_rows / 2);
    let matches = filtered_indices(tabs, &sidebar.filter, &sidebar.query);
    if matches.is_empty() || slots == 0 {
        return None;
    }
    let sel = sidebar.selected.min(matches.len().saturating_sub(1));
    let scroll = if sel < slots { 0 } else { sel + 1 - slots };
    let slot = usize::from(row - list_top) / 2;
    matches.get(scroll + slot).copied().map(SidebarHit::Note)
}
