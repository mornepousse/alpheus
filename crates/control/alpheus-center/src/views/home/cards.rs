//! The dashboard's cards: a slider, the keyboard backlight, the energy profiles, the connections and the devices.

use crate::app::center::App;
use crate::look::shape::Shape;
use crate::look::theme::Theme;
use crate::state::intent::action::Action;
use crate::state::intent::command::profile_label;
use crate::state::item::slider_id::SliderId;
use crate::state::loadable::Loadable;
use crate::ui::digits::big_glyph;
use crate::ui::draw::{clear, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink;
use crate::views::home::{BRIGHTNESS, SliderCard, width};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Widget};

/// What one row of a dashboard list shows.
struct ListLine<'a> {
    glyph: &'a str,
    hue: Color,
    name: &'a str,
    tag: &'a str,
    tag_style: Style,
}

/// A card's frame, as the theme's shape cuts it: quiet at rest, in `hue` with a filled title when
/// focused. Returns the inside.
fn card(buf: &mut Buffer, r: Rect, title: &str, hue: Color, focused: bool, th: &Theme) -> Rect {
    clear(buf, r, Style::default().bg(th.bg).fg(th.fg));
    let (border, sides) = ink::frame(th.shape, focused);
    let (bstyle, tstyle) = match (focused, th.shape == Shape::Line) {
        (_, true) => (
            Style::default().fg(if focused { hue } else { th.raised }),
            Style::default().fg(hue).add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        ),
        (true, false) => (Style::default().fg(hue), Style::default().fg(th.on_accent).bg(hue).add_modifier(Modifier::BOLD)),
        (false, false) => (Style::default().fg(th.raised), Style::default().fg(hue).add_modifier(Modifier::BOLD)),
    };
    let block = Block::default()
        .borders(sides)
        .border_type(border)
        .border_style(bstyle)
        .title(ratatui::text::Span::styled(title.to_string(), tstyle));
    let inner = block.inner(r);
    block.render(r, buf);
    inner
}

/// `"✗ <error>"` on the inside's second row, cut to fit.
fn failed(buf: &mut Buffer, inner: Rect, y: u16, e: &str, th: &Theme) {
    let text = truncate(&format!("✗ {e}"), usize::from(inner.width.saturating_sub(2)));
    put(buf, inner, inner.x + 1, y, &text, Style::default().fg(th.error));
}

/// A volume or brightness card: the value in big digits, the `muted` tag, a two-row gauge and, as
/// the height allows, its ticks and (focused) the keys that adjust it.
pub(super) fn slider_card(buf: &mut Buffer, r: Rect, app: &App, spec: SliderCard<'_>, hits: &mut HitMap) {
    let SliderCard { i, id, title, hue } = spec;
    let th = &app.theme;
    let focused = app.focus == i;
    let inner = card(buf, r, title, hue, focused, th);
    hits.push(r, Target::Item(i));
    if inner.height < 5 || inner.width < 12 {
        return;
    }
    match app.slider_loadable(id) {
        Loadable::Loading => {
            put(buf, inner, inner.x + 1, inner.y + 1, "…", Style::default().fg(th.muted));
        }
        Loadable::Failed(e) => failed(buf, inner, inner.y + 1, &e, th),
        Loadable::Ready(p) => {
            let muted = app.slider_muted(id);
            // A tall card leaves one row between its title and the digits; the rest is laid out below it.
            let inner = if inner.height >= 7 { Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 1) } else { inner };
            // The value in big digits, then "%".
            let mut x = inner.x + 1;
            for ch in p.to_string().chars() {
                x += big_glyph(buf, inner, x, inner.y, ch, 1, Style::default().fg(th.fg)) + 1;
            }
            put(buf, inner, x, inner.y + 2, "%", Style::default().fg(th.muted));
            if muted {
                // The word when it fits, else the glyph.
                let tag = if x + 2 + 7 <= inner.right() { " muted " } else { " 󰝟 " };
                put(buf, inner, x + 2, inner.y + 2, tag, Style::default().fg(th.on_accent).bg(th.warn).add_modifier(Modifier::BOLD));
            }
            // A two-row gauge (full blocks, then a dim track); a blank row above it, its ticks and the
            // focused card's hint below it, as the height allows.
            let gw = inner.width - 2;
            let gy = if inner.height >= 8 { inner.y + 4 } else { inner.y + 3 };
            let ink = if muted { th.muted } else { hue };
            let filled = (u32::from(p.min(100)) * u32::from(gw) + 50) / 100;
            for k in 0..gw {
                let on = u32::from(k) < filled;
                let style = Style::default().fg(if on { ink } else { th.raised });
                put(buf, inner, inner.x + 1 + k, gy, if on { "█" } else { " " }, style);
                put(buf, inner, inner.x + 1 + k, gy + 1, if on { "█" } else { "▔" }, style);
            }
            hits.push(Rect::new(inner.x + 1, gy, gw, 2), Target::Slider { item: i });
            let below = inner.bottom().saturating_sub(gy + 2);
            if below >= 1 {
                // Ticks at 0, 25, 50, 75 and 100 %.
                for q in 0..=4u16 {
                    put(buf, inner, inner.x + 1 + (gw - 1) * q / 4, gy + 2, "╵", Style::default().fg(th.muted));
                }
            }
            if below >= 2 && focused {
                let km = &app.keymap;
                let hint = format!("{}/{} adjust · click the gauge", km.label(Action::Decrease), km.label(Action::Increase));
                put(buf, inner, inner.x + 1, inner.bottom() - 1, &truncate(&hint, usize::from(gw)), Style::default().fg(th.muted));
            }
        }
    }
}

/// The brightness card when the keyboard has a backlight too: each gauge is a label with its
/// percentage and a one-row bar, the screen's above the keyboard's (the digits make room); the
/// focused one's label is bold.
pub(super) fn backlight_card(buf: &mut Buffer, r: Rect, app: &App, kbd: usize, hits: &mut HitMap) {
    let th = &app.theme;
    let focused = app.focus == BRIGHTNESS || app.focus == kbd;
    let inner = card(buf, r, " 󰃠 Brightness ", th.yellow, focused, th);
    hits.push(r, Target::Item(BRIGHTNESS));
    if inner.height < 5 || inner.width < 12 {
        return;
    }
    let gap = u16::from(inner.height >= 6);
    for (n, (id, item, label)) in [(SliderId::Brightness, BRIGHTNESS, "Screen"), (SliderId::Kbd, kbd, "Keyboard")].into_iter().enumerate() {
        let y = inner.y + n as u16 * (2 + gap);
        let name = Style::default().fg(if app.focus == item { th.fg } else { th.muted });
        let name = if app.focus == item { name.add_modifier(Modifier::BOLD) } else { name };
        put(buf, inner, inner.x + 1, y, label, name);
        hits.push(Rect::new(inner.x, y, inner.width, 1), Target::Item(item));
        match app.slider_loadable(id) {
            Loadable::Loading => {
                put(buf, inner, inner.x + 1, y + 1, "…", Style::default().fg(th.muted));
            }
            Loadable::Failed(e) => failed(buf, inner, y + 1, &e, th),
            Loadable::Ready(p) => {
                let value = format!("{p} %");
                put(buf, inner, inner.right().saturating_sub(width(&value) + 1), y, &value, Style::default().fg(th.fg));
                let gw = inner.width - 2;
                let filled = (u32::from(p.min(100)) * u32::from(gw) + 50) / 100;
                for k in 0..gw {
                    let on = u32::from(k) < filled;
                    let style = Style::default().fg(if on { th.yellow } else { th.raised });
                    put(buf, inner, inner.x + 1 + k, y + 1, if on { "█" } else { "▔" }, style);
                }
                hits.push(Rect::new(inner.x + 1, y + 1, gw, 1), Target::Slider { item });
            }
        }
    }
}

/// The energy card: one row per available profile, the active one filled in the card's green.
pub(super) fn profile_card(buf: &mut Buffer, r: Rect, app: &App, item: usize, hits: &mut HitMap) {
    let th = &app.theme;
    let focused = app.focus == item;
    let inner = card(buf, r, " 󰓅 Power profile ", th.green, focused, th);
    hits.push(r, Target::Item(item));
    match &app.data.profiles {
        Loadable::Loading => {
            put(buf, inner, inner.x + 1, inner.y + 1, "…", Style::default().fg(th.muted));
        }
        Loadable::Failed(e) => failed(buf, inner, inner.y + 1, e, th),
        Loadable::Ready(p) => {
            // One row in two when they fit so, with a margin above when there is room.
            let n = u16::try_from(p.available.len()).unwrap_or(u16::MAX);
            let step = if inner.height >= (2 * n).saturating_sub(1) { 2 } else { 1 };
            let top = if inner.height > 2 * n { 1 } else { 0 };
            for (j, name) in p.available.iter().enumerate() {
                let y = inner.y + top + step * j as u16;
                if y >= inner.bottom() {
                    break;
                }
                let glyph = match name.as_str() {
                    "performance" => "󰓅",
                    "power-saver" => "󰌪",
                    _ => "󰾅",
                };
                let row = Rect::new(inner.x + 1, y, inner.width.saturating_sub(2), 1);
                let active = *name == p.active;
                let style = if active {
                    Style::default().fg(th.on_accent).bg(th.green).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(th.ink(th.muted, th.pill, 3.0)).bg(th.pill)
                };
                clear(buf, row, style);
                let text = truncate(&format!("{glyph}  {}", profile_label(name)), usize::from(row.width.saturating_sub(1)));
                let end = row.x + 1 + width(&text);
                put(buf, row, row.x + 1, y, &text, style);
                // The dot only beside a whole label.
                if active && end < row.right().saturating_sub(2) {
                    put(buf, row, row.right() - 2, y, "●", style);
                }
                hits.push(row, Target::ProfileOption(j));
            }
        }
    }
}

/// One list row: the glyph, the name, and the tag right-aligned when the whole name still fits
/// beside it (else the name alone, cut only when even that does not fit).
fn list_row(buf: &mut Buffer, inner: Rect, y: u16, line: &ListLine<'_>, th: &Theme) {
    let &ListLine { glyph, hue, name, tag, tag_style } = line;
    put(buf, inner, inner.x + 1, y, glyph, Style::default().fg(th.ink(hue, th.bg, 3.0)));
    let nx = inner.x + 3;
    let end = inner.right().saturating_sub(1);
    let tw = width(tag);
    let fits_beside = nx + width(name) + 1 + tw <= end;
    let room = usize::from(end.saturating_sub(nx));
    put(buf, inner, nx, y, &truncate(name, room), Style::default().fg(th.fg));
    if fits_beside {
        put(buf, inner, end - tw, y, tag, tag_style);
    }
}

/// The Connections list: one row per active connection, or why there is none.
pub(super) fn connections_card(buf: &mut Buffer, r: Rect, app: &App) {
    let th = &app.theme;
    let inner = card(buf, r, " 󰛳 Connections ", th.cyan, false, th);
    match &app.data.network {
        Loadable::Ready(n) if !n.active.is_empty() => {
            for (k, c) in n.active.iter().enumerate() {
                let y = inner.y + k as u16;
                if y >= inner.bottom() {
                    break;
                }
                let (glyph, hue) = match c.kind.as_str() {
                    "Wi-Fi" => ("󰖩", th.cyan),
                    "Ethernet" => ("󰈀", th.green),
                    "WireGuard" | "VPN" => ("󰦝", th.purple),
                    _ => ("󰛳", th.muted),
                };
                // The tag is `fg_dim` (else `fg`) on `pill`; only the glyph carries the hue.
                let tag = Style::default().fg(th.ink(th.muted, th.pill, 3.0)).bg(th.pill);
                let kind = format!(" {} ", c.kind);
                list_row(buf, inner, y, &ListLine { glyph, hue, name: &c.name, tag: &kind, tag_style: tag }, th);
            }
        }
        Loadable::Failed(e) => failed(buf, inner, inner.y, e, th),
        Loadable::Loading => {
            put(buf, inner, inner.x + 1, inner.y, "…", Style::default().fg(th.muted));
        }
        Loadable::Ready(_) => {
            put(buf, inner, inner.x + 1, inner.y, "no connection", Style::default().fg(th.muted));
        }
    }
}

/// The Devices list: one row per connected Bluetooth device, or why there is none.
pub(super) fn devices_card(buf: &mut Buffer, r: Rect, app: &App) {
    let th = &app.theme;
    let inner = card(buf, r, " 󰂯 Devices ", th.purple, false, th);
    match &app.data.bluetooth {
        Loadable::Ready(b) if !b.powered => {
            put(buf, inner, inner.x + 1, inner.y, "Bluetooth is off", Style::default().fg(th.muted));
        }
        Loadable::Ready(b) if !b.connected.is_empty() => {
            for (k, d) in b.connected.iter().enumerate() {
                let y = inner.y + k as u16;
                if y >= inner.bottom() {
                    break;
                }
                let tag_style = Style::default().fg(th.ok);
                list_row(buf, inner, y, &ListLine { glyph: "󰂱", hue: th.purple, name: &d.name, tag: "● connected", tag_style }, th);
            }
        }
        Loadable::Failed(e) => failed(buf, inner, inner.y, e, th),
        Loadable::Loading => {
            put(buf, inner, inner.x + 1, inner.y, "…", Style::default().fg(th.muted));
        }
        Loadable::Ready(_) => {
            put(buf, inner, inner.x + 1, inner.y, "nothing connected", Style::default().fg(th.muted));
        }
    }
}
