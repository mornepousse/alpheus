//! Lists drawn as rows of cells, shared by every box and menu.
//!
//! The launcher's box, a tray menu, the calendar, the panels and the popups all draw through this
//! folder: a pixel frame (`Boxed`, `boxed.rs`), a row (`row.rs`: an icon, its text, a right-aligned
//! muted text, the selection inverted to the pane's end), and here the text that fits a row and the
//! selection arithmetic — clamped, never wrapping, skipping the rows that cannot be selected. Pure:
//! every row is a `Grid` written only through `Grid::write`, so controls never reach a cell and a
//! wide character is never cut.
//!
//! Never:
//! - wrap the selection round: every list in alpheus stops at its first and last row, which the
//!   features' own tests pin (the timer's popup, the quick panel, the power menu);
//! - select a row that cannot act (a heading, a separator);
//! - read a clock or touch the outside: the caller hands in everything.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/launcher.md, docs/features/tray.md
//! (the menus), docs/features/quick-settings.md (the rows and their details).

use crate::layout::grid::text_width;
use crate::layout::grid::truncate::truncate;

pub use alpheus_paint::overlay::cells::EIGHTHS;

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
