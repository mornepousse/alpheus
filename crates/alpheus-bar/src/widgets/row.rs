//! `Row`, one row of a list, and how it is written into a grid.

use crate::layout::grid::style::Style;
use crate::layout::grid::truncate::truncate;
use crate::layout::grid::{Grid, text_width};

/// Most cells a right-aligned kind takes (the launcher's KIND_MAX).
pub const RIGHT_MAX: u16 = 20;

/// One list row's content.
pub struct Row<'a> {
    pub icon: Option<char>,
    /// The icon's style when not selected: ACCENT for the launcher, ACCENT2 for a menu's toggles,
    /// MUTED for a menu's back arrow.
    pub icon_style: Style,
    pub text: &'a str,
    /// Right-aligned, MUTED (launcher kinds; menu submenu marker "▸").
    pub right: &'a str,
    /// NORMAL, or MUTED for a disabled menu entry.
    pub style: Style,
    pub selected: bool,
}

/// Writes `row` between `start` and `end` (excluded) of `g`, exactly as the launcher draws a result:
/// the selection SELECTED across the whole span, one blank cell, the icon (`icon_style`) and a space, the
/// text truncated with "…", the right text (at most RIGHT_MAX cells) right-aligned one cell from `end`.
pub fn row(g: &mut Grid, start: u16, end: u16, r: &Row) {
    let pick = |s: Style| if r.selected { Style::SELECTED } else { s };
    if r.selected {
        g.write(start, end, &" ".repeat(usize::from(end.saturating_sub(start))), Style::SELECTED);
    }
    let mut x = start + 1;
    if let Some(c) = r.icon {
        x = g.write(x, end, &c.to_string(), pick(r.icon_style));
        x = g.write(x, end, " ", pick(Style::NORMAL));
    }
    // At the minimum width, RIGHT_MAX alone can still reach past the icon (whose space `x`
    // already claimed) into the frame: clamped so the right column never starts to the left
    // of where the icon ends.
    let max_right = RIGHT_MAX.min(end.saturating_sub(x).saturating_sub(2));
    let right = truncate(r.right, max_right);
    let right_width = text_width(&right);
    let text_end = if right_width > 0 { end.saturating_sub(right_width + 2) } else { end.saturating_sub(1) };
    g.write(x, text_end, &truncate(r.text, text_end.saturating_sub(x)), pick(r.style));
    if right_width > 0 {
        g.write(end.saturating_sub(right_width + 1), end, &right, pick(Style::MUTED));
    }
}
