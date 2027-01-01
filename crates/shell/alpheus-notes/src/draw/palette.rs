//! Contextual actions palette (`Ctrl+K`) overlay renderer inside the editor pane.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use crate::edit::palette::{ActionMenuContext, ActionMenuState, filtered_items};
use alpheus_bar::layout::grid::{self, Grid, style::Style, truncate::truncate};

/// Geometry of the editor area where the palette renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionMenuRect {
    pub left: u16,
    pub width: u16,
    pub top: u16,
    pub rows: u16,
}

/// Renders the `Ctrl+K` actions palette over the editor's text rows.
pub fn draw_palette(rows: &mut [Grid], palette: &ActionMenuState, ctx: ActionMenuContext, rect: ActionMenuRect) {
    let left = rect.left;
    let right = left.saturating_add(rect.width);
    if rect.rows == 0 || rect.width == 0 {
        return;
    }

    // Row 0: filter prompt `> query`.
    if let Some(g) = rows.get_mut(usize::from(rect.top)) {
        let x = g.write(left, right, "> ", Style::BOLD_ACCENT);
        let avail = right.saturating_sub(x);
        if palette.query.is_empty() {
            let cx = g.write(x, right, " ", Style::ACTIVE);
            g.write(cx, right, &truncate("type an action…", right.saturating_sub(cx)), Style::MUTED);
        } else {
            let shown = truncate(&palette.query, avail.saturating_sub(1));
            let after = g.write(x, right, &shown, Style::NORMAL);
            if after < right {
                g.write(after, right, " ", Style::ACTIVE);
            }
        }
    }

    // Row 1: subtle separator.
    if rect.rows >= 2
        && let Some(g) = rows.get_mut(usize::from(rect.top.saturating_add(1)))
    {
        let rule: String = std::iter::repeat_n('─', usize::from(rect.width)).collect();
        g.write(left, right, &rule, Style::MUTED);
    }

    // Rows 2..: filtered contextual actions.
    let list_top = rect.top.saturating_add(2);
    let list_rows = usize::from(rect.rows.saturating_sub(2));
    if list_rows == 0 {
        return;
    }
    let items = filtered_items(ctx, &palette.query);
    if items.is_empty() {
        if let Some(g) = rows.get_mut(usize::from(list_top)) {
            g.write(left, right, &truncate("  no matching action", rect.width), Style::MUTED);
        }
        return;
    }

    let sel = palette.selected.min(items.len().saturating_sub(1));
    let scroll = if sel < list_rows { 0 } else { sel + 1 - list_rows };

    for (slot, item) in items.iter().skip(scroll).take(list_rows).enumerate() {
        let Some(g) = rows.get_mut(usize::from(list_top.saturating_add(slot as u16))) else { continue };
        let selected = scroll + slot == sel;
        if selected {
            let blank: String = std::iter::repeat_n(' ', usize::from(rect.width)).collect();
            g.write(left, right, &blank, Style::SELECTED);
        }
        let label_style = if selected { Style::SELECTED } else { Style::NORMAL };
        let key_style = if selected { Style::SELECTED } else { Style::MUTED };
        let prefix = if selected { "▸ " } else { "  " };
        let x = g.write(left, right, prefix, label_style);
        let label_end = if item.shortcut.is_empty() {
            right
        } else {
            let kw = grid::text_width(item.shortcut);
            let kcol = right.saturating_sub(kw);
            if kcol > x.saturating_add(4) {
                g.write(kcol, right, item.shortcut, key_style);
                kcol.saturating_sub(1)
            } else {
                right
            }
        };
        g.write(x, label_end, &truncate(item.label, label_end.saturating_sub(x)), label_style);
    }
}
