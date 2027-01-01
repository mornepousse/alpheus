//! The notification bubbles' layout: each shown notification as a boxed set of rows.
//! It also says where a bubble sits in the stack, what a click on it does, and how the settings of the control center reach the center
//! (`reconfigure`, `apps`).
//!
//! Never:
//! - talk to Wayland or a bus, start a thread or run a command;
//! - read the clock: the time a bubble shows is passed in (`now`, local minutes since 1970);
//! - panic (clippy denies it, see `lib.rs`).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("The bubbles move to the focused output only when the stack changes").

use crate::notify::shown::Shown;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::{
    sys::clock::{DAY_MINUTES, SHORT_MONTHS, civil_from_days},
    width::truncate_title,
};

/// Logical px between two bubbles, and between the bar and the first one.
pub const GAP: u32 = 6;

/// Body lines a bubble shows at most.
pub const BODY_LINES: usize = 3;

/// One bubble: its notification (id and revision: a late click on a replaced one does nothing) and
/// its rows, padded like the popups' (`boxed::padded`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleBox {
    pub id: u32,
    pub revision: u32,
    pub boxed: Boxed,
    pub critical: bool,
}

/// When a notification came (`at`, local minutes since 1970, `clock::local_minutes`), seen at
/// `now`: "14:02" on the same day, else the short date, "Oct 8".
pub fn clock(at: u32, now: u32) -> String {
    if at / DAY_MINUTES != now / DAY_MINUTES {
        let (_, month, day) = civil_from_days(i64::from(at / DAY_MINUTES));
        // `clamp(1, 12)` keeps the index inside the table of twelve names, whatever the date.
        return format!("{} {day}", SHORT_MONTHS[usize::from(month.clamp(1, 12)) - 1]);
    }
    let minute = at % DAY_MINUTES;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// The body as a bubble shows it: split on `\n`, blank lines dropped, at most `BODY_LINES`, each cut
/// to `width` cells (cluster-aware); the last one shown ends with "…" when lines were left out.
pub fn body_lines(body: &str, width: u16) -> Vec<String> {
    let lines: Vec<&str> = body.split('\n').map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let mut out: Vec<String> = lines.iter().take(BODY_LINES).map(|l| truncate_title(l, width)).collect();
    // More lines than fit: the last one shown ends with "…". The condition is a chain: every line
    // must hold, and `let (Some(last), Some(line))` names the last shown line and its source text.
    if lines.len() > BODY_LINES
        && let (Some(last), Some(line)) = (out.last_mut(), lines.get(BODY_LINES - 1))
        && !last.ends_with('…')
    {
        let cut = truncate_title(line, width.saturating_sub(1));
        *last = if cut.ends_with('…') { cut } else { format!("{cut}…") };
    }
    out
}

/// One bubble's rows, `width` cells of content, its time as seen at `now` (`clock`).
fn bubble(shown: &Shown, width: u16, now: u32) -> BubbleBox {
    let e = shown.entry;
    let mut rows = Vec::with_capacity(2 + BODY_LINES + usize::from(e.value.is_some()));
    let mut header = Grid::empty(width);
    let glyph = if shown.critical { Style::URGENT } else { Style::ACCENT };
    let x = header.write(0, width, &e.glyph.to_string(), glyph);
    let x = header.write(x, width, " ", Style::NORMAL);
    // The app name stops one cell before the time: a long one is cut, the time always shows.
    let time = clock(e.at, now);
    let time_width = text_width(&time);
    let app_end = width.saturating_sub(time_width + 1);
    header.write(x, app_end, &truncate_title(&e.app, app_end.saturating_sub(x)), Style::NORMAL);
    header.write(width.saturating_sub(time_width), width, &time, Style::MUTED);
    rows.push(header);
    if !e.summary.trim().is_empty() {
        let mut g = Grid::empty(width);
        g.write(0, width, &truncate_title(&e.summary, width), Style::BOLD);
        rows.push(g);
    }
    for line in body_lines(&e.body, width) {
        let mut g = Grid::empty(width);
        g.write(0, width, &line, Style::NORMAL);
        rows.push(g);
    }
    if let Some(value) = e.value {
        rows.push(value_row(value.min(100), width, shown.critical));
    }
    BubbleBox { id: e.id, revision: e.revision, boxed: boxed::padded(&rows), critical: shown.critical }
}

/// "━━━━━━━━────────────  65%" across `width` cells: filled in accent (urgent when critical),
/// remaining track and right-aligned percentage muted.
fn value_row(pct: u8, width: u16, critical: bool) -> Grid {
    let mut g = Grid::empty(width);
    let pct_text = format!("{pct:>3}%");
    let pct_w = text_width(&pct_text);
    let bar = width.saturating_sub(pct_w.saturating_add(1));
    let filled = (u32::from(pct) * u32::from(bar) / 100) as u16;
    let on = if critical { Style::URGENT } else { Style::ACCENT };
    let x = g.write(0, bar, &"━".repeat(usize::from(filled)), on);
    g.write(x, bar, &"─".repeat(usize::from(bar.saturating_sub(filled))), Style::MUTED);
    g.write(width.saturating_sub(pct_w), width, &pct_text, Style::MUTED);
    g
}

/// The stack as drawn, top to bottom, in the order given (`Center::bubbles`), the times as seen at
/// `now` (local minutes since 1970).
pub fn stack(shown: &[Shown], width: u16, now: u32) -> Vec<BubbleBox> {
    shown.iter().map(|s| bubble(s, width, now)).collect()
}

/// Each bubble's (top, height) in logical px, top to bottom, `gap` px apart.
pub fn spans(heights: &[u32], gap: u32) -> Vec<(u32, u32)> {
    let mut top = 0u32;
    heights
        .iter()
        .map(|&h| {
            let span = (top, h);
            top = top.saturating_add(h).saturating_add(gap);
            span
        })
        .collect()
}

/// The surface's logical height: the last bubble's bottom.
pub fn total_height(spans: &[(u32, u32)]) -> u32 {
    match spans.last() {
        Some(&(top, h)) => top.saturating_add(h),
        None => 0,
    }
}

/// The bubble under a pointer `y` logical px from the surface's top; None in a gap or past the last.
pub fn hit(spans: &[(u32, u32)], y: f64) -> Option<usize> {
    if !y.is_finite() || y < 0.0 {
        return None;
    }
    spans.iter().position(|&(top, h)| y >= f64::from(top) && y < f64::from(top) + f64::from(h))
}

/// A logical size as the `i32` Wayland takes; one too large for it stops at the largest.
fn px(v: u32) -> i32 {
    i32::try_from(v).unwrap_or(i32::MAX)
}

/// The input region: one rect per bubble, `width` logical px wide, (x, y, w, h); the gaps
/// are left out, so a click between two bubbles reaches the window under them.
pub fn input_rects(spans: &[(u32, u32)], width: u32) -> Vec<(i32, i32, i32, i32)> {
    spans.iter().map(|&(top, h)| (0, px(top), px(width), px(h))).collect()
}

/// Whether the stack moves to the focused output: only when what it shows changed (a bubble never
/// jumps under the pointer because the focus followed the mouse), and only to an output known by
/// name that is not the one it is on.
pub fn moves(stack_changed: bool, focused: Option<&str>, on: Option<&str>) -> bool {
    stack_changed && focused.is_some() && focused != on
}

/// The scale a new bubbles surface starts at: its output's (`target`, the focused one) when known;
/// on the compositor's choice of output, 1, never a guess from another output: the compositor's
/// `preferred_buffer_scale` (or the surface entering its output) corrects it before the first frame
/// that matters. Never below 1.
pub fn start_scale(target: Option<i32>) -> i32 {
    target.unwrap_or(1).max(1)
}

/// Whether the output that went (`gone`) holds the bubbles placed on `on`. None (the compositor's
/// choice) is never held here: the compositor's own `closed` takes them down.
pub fn holds<T: PartialEq>(on: Option<&T>, gone: &T) -> bool {
    on == Some(gone)
}
