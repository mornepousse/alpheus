//! The Appearance tab's preview, drawn in cells: a mini bar and a mini menu of the previewed theme.
//! The bar is in the chosen style (`mini_bar` for the flat line, `mini_blocks` for the other five styles).
//! Moved out of `appearance.rs` so that file has room for the tab's own rows.
//!
//! Never:
//! - change the state or read a file: everything here reads the roles it is given;
//! - draw outside `clip`: every `put` is clipped to it.
//!
//! See: docs/features/themes.md.

pub(in crate::views) mod blocks;
pub(super) mod mini;

use crate::look::theme::color;
use crate::ui::draw::put;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Cells of the mini bar's four modules ("♪ 84% ≈ ▮ 15% ▤ 6G") and of its clock.
const MODULES_W: u16 = 18;
const CLOCK_W: u16 = 5;

/// A frame of `r` in `border` over `bg`, the inside filled with `bg`.
fn frame(buf: &mut Buffer, clip: Rect, r: Rect, bg: Style, border: Style) {
    if r.width < 2 || r.height < 2 {
        return;
    }
    let inner = r.width - 2;
    let line = |l: &str, m: &str, rt: &str| format!("{l}{}{rt}", m.repeat(usize::from(inner)));
    put(buf, clip, r.x, r.y, &line("┌", "─", "┐"), border);
    for y in r.y + 1..r.bottom() - 1 {
        put(buf, clip, r.x, y, &line("│", " ", "│"), border);
        put(buf, clip, r.x + 1, y, &" ".repeat(usize::from(inner)), bg);
    }
    put(buf, clip, r.x, r.bottom() - 1, &line("└", "─", "┘"), border);
}

/// The bar of the previewed theme: workspaces (one visible on another output), a title, four modules (sound, network, battery,
/// memory) tinted by `colors` with the theme's hues, and a clock. The battery is low, so it shows
/// the warn colour whatever the setting (a state wins over its hue).
pub(in crate::views) fn mini_bar(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles, colors: ModuleColors) {
    let bg = Style::default().fg(color(p.fg)).bg(color(p.bar_bg));
    let border = Style::default().fg(color(p.border_over(p.bar_bg))).bg(color(p.bar_bg));
    frame(buf, clip, r, bg, border);
    let (x, y) = (r.x + 1, r.y + 1);
    let inner = Rect::new(x, y, r.width.saturating_sub(2), 1).intersection(clip);
    let on = |c| bg.fg(color(c));
    let mut cx = x;
    cx += put(buf, inner, cx, y, " 1 ", Style::default().fg(color(p.on_accent)).bg(color(p.accent_container)).add_modifier(Modifier::BOLD));
    // Visible on another output: the daemon's `Style::SURFACE`, fg on pill_bg.
    cx += put(buf, inner, cx, y, " 2 ", bg.bg(color(p.pill_bg)));
    cx += put(buf, inner, cx, y, " 3!", on(p.urgent));
    put(buf, inner, cx + 1, y, "notes.md", bg);
    // Right-aligned, only when it fits after the title.
    let modules = MODULES_W + 1 + CLOCK_W;
    let tx = inner.right().saturating_sub(modules + 1);
    if tx > cx + 9 {
        let icon = |hue: Rgb| if colors == ModuleColors::None { bg } else { on(hue) };
        // Pills under flat is full.
        let text = |hue: Rgb| if matches!(colors, ModuleColors::Full | ModuleColors::Pills) { on(hue) } else { bg };
        let h = &p.hues;
        let mut mx = tx;
        mx += put(buf, inner, mx, y, "♪", icon(h.blue));
        mx += put(buf, inner, mx, y, " 84% ", text(h.blue));
        mx += put(buf, inner, mx, y, "≈ ", icon(h.cyan));
        mx += put(buf, inner, mx, y, "▮", on(p.warn));
        mx += put(buf, inner, mx, y, " 15% ", on(p.warn));
        mx += put(buf, inner, mx, y, "▤", icon(h.yellow));
        put(buf, inner, mx, y, " 6G", text(h.yellow));
        put(buf, inner, tx + MODULES_W + 1, y, "14:05", on(p.accent));
    }
}

/// `style` with `c` as its background when there is one: None leaves the cell's own background
/// (the tab's), which is how the preview shows a transparent bar.
fn on(style: Style, c: Option<Rgb>) -> Style {
    match c {
        Some(c) => style.bg(color(c)),
        None => style,
    }
}

/// The menu of the previewed theme: a selected row, a checked row and a plain one.
pub(in crate::views) fn mini_menu(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles) {
    let bg = Style::default().fg(color(p.fg)).bg(color(p.popup_bg));
    let border = Style::default().fg(color(p.border_over(p.popup_bg))).bg(color(p.popup_bg));
    frame(buf, clip, r, bg, border);
    let x = r.x + 1;
    let inner_w = usize::from(r.width.saturating_sub(2));
    let sel = Style::default().fg(color(p.fg)).bg(color(p.selection));
    put(buf, clip, x, r.y + 1, &format!(" {:<w$}", "Open", w = inner_w.saturating_sub(1)), sel);
    put(buf, clip, x + 1, r.y + 2, "✓", bg.fg(color(p.accent2)));
    put(buf, clip, x + 3, r.y + 2, "Mute", bg);
    put(buf, clip, x + 3, r.y + 3, "Low", bg);
}
