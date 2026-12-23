//! Lists drawn as rows of cells, shared by every box and menu.
//!
//! The launcher's box, a tray menu, the calendar, the panels and the popups all draw through this:
//! a pixel frame (`Boxed`), a row (an icon, its text, a right-aligned muted text, the selection
//! inverted to the pane's end), the lines the painter draws between rows, and the selection
//! arithmetic — clamped, never wrapping, skipping the rows that cannot be selected. Pure: every
//! row is a `Grid` written only through `Grid::write`, so controls never reach a cell and a wide
//! character is never cut.
//!
//! Never:
//! - wrap the selection round: every list in alpheus stops at its first and last row, which the
//!   features' own tests pin (the timer's popup, the quick panel, the power menu);
//! - select a row that cannot act (a heading, a separator);
//! - read a clock or touch the outside: the caller hands in everything.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/launcher.md, docs/features/tray.md
//! (the menus), docs/features/quick-settings.md (the rows and their details).

use crate::layout::grid::{Grid, Style, text_width, truncate};
use crate::layout::target::Target;

/// Most cells a right-aligned kind takes (the launcher's KIND_MAX).
pub const RIGHT_MAX: u16 = 20;

/// A boxed surface's content with the bar's zone targets.
pub type Boxed = alpheus_surface::boxed::Boxed<Target>;

pub use alpheus_paint::overlay::EIGHTHS;
pub use alpheus_surface::boxed::{Edge, Graph, Series, Shape, ShapeKind, boxed, padded};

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

/// The end of `s` that fits in `max` cells, "…" first when cut: the
/// input line keeps showing what is being typed.
pub fn tail(s: &str, max: u16) -> String {
    if text_width(s) <= max {
        return s.to_string();
    }
    let reversed: String = s.chars().rev().collect();
    let cut = truncate(&reversed, max);
    // Exactly the one ellipsis `truncate` just appended: `s` may legitimately end with its
    // own "…", right where the cut falls — `trim_end_matches` would eat that one too.
    let stripped = cut.strip_suffix('…').unwrap_or(&cut);
    let kept: String = stripped.chars().rev().collect();
    format!("…{kept}")
}

/// Greedy word wrap to `width` cells, words too long cut with "…". A word that `split_whitespace`
/// handed us but that displays as nothing (a lone bidi mark between two spaces) is skipped
/// outright: kept, it would still occupy a word slot and force a separating space around
/// something invisible — a double space, or a "blank" line made only of such marks.
pub fn wrap(text: &str, width: u16) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let word = truncate(word, width);
        if text_width(&word) == 0 {
            continue;
        }
        if !line.is_empty() && text_width(&line) + 1 + text_width(&word) > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Moves `selected` by `delta` over `len` rows, skipping unselectable ones, clamped (no wrap); stays put
/// when nothing selectable lies that way. The target is `selected + delta` clamped to the list; an
/// unselectable target goes on in the same direction to the next selectable row, else back to the
/// selectable row nearest the target (still beyond `selected`).
pub fn step(selected: usize, delta: i32, len: usize, selectable: impl Fn(usize) -> bool) -> usize {
    if len == 0 || delta == 0 {
        return selected;
    }
    let last = len - 1;
    let target = (selected as i64).saturating_add(i64::from(delta)).clamp(0, last as i64) as usize;
    if delta > 0 {
        (target..=last).find(|&i| selectable(i)).or_else(|| (selected + 1..target).rev().find(|&i| selectable(i))).unwrap_or(selected)
    } else {
        (0..=target).rev().find(|&i| selectable(i)).or_else(|| (target + 1..selected).find(|&i| selectable(i))).unwrap_or(selected)
    }
}

pub fn first_selectable(len: usize, selectable: impl Fn(usize) -> bool) -> Option<usize> {
    (0..len).find(|&i| selectable(i))
}

pub fn last_selectable(len: usize, selectable: impl Fn(usize) -> bool) -> Option<usize> {
    (0..len).rev().find(|&i| selectable(i))
}

/// The first visible row so that `selected` is visible and no blank row is left at the bottom.
pub fn keep_visible(selected: usize, top: usize, rows: usize, len: usize) -> usize {
    let rows = rows.max(1);
    let last_top = len.saturating_sub(rows);
    let top = if selected < top {
        selected
    } else if selected >= top.saturating_add(rows) {
        selected + 1 - rows
    } else {
        top
    };
    top.min(last_top)
}
