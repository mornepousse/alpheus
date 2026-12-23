//! The Home tab as a dashboard: a block-digit clock with the date, a greeting and a one-line
//! summary; a card per setting; three or four tiles; the connections and the devices.
//!
//! The cards are volume and brightness (big digits and a gauge) and the energy profiles; the tiles
//! are Wi-Fi, Bluetooth, do not disturb and, when bar.toml configures it, keep awake, filled with
//! their hue when on. Each domain keeps its hue (sound blue, brightness yellow, energy green, Wi-Fi
//! cyan, Bluetooth purple, do-not-disturb red, keep-awake orange). The six or seven items and their
//! order are `App::items()`'s (`app/home/mod.rs`), so keys, the palette and the mouse work as on the
//! rows.
//!
//! The dashboard is laid out for an 87 by 26 window (the size it is tested at) first (a 67 by 20
//! body beside the rail: one-cell digits, the date, greeting and summary stacked, compact cards
//! and tiles), and grows into larger bodies. Without the rail, or in a body below `MIN_W` by
//! `MIN_H`, `row::render` draws the rows instead, and this file also holds the shortcut hints and the local time the clock shows.
//!
//! Never:
//! - change the state: everything here reads the `App` and fills the cells and the map of
//!   clickable regions;
//! - read a clock by itself in a draw: the time is passed in as `LocalTime`, so a test can draw at
//!   any time (`LocalTime::now` is called once per redraw, by `ui::render::render`);
//! - hard-code a key in a hint: the hints are built from the keymap (`App::keymap`).
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center draws its rail from 84 by 26 cells, and its dashboard from 64 by 20").

use crate::app::App;
use crate::app::keymap::Keymap;
use crate::look::shape::Shape;
use crate::look::theme::Theme;
use crate::state::intent::action::Action;
use crate::state::intent::command::profile_label;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::ui::digits::big_glyph;
use crate::ui::draw::{clear, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::ink;
use crate::ui::rail::plural;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, Widget};

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab; `adjust` is the label of the two adjust keys.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, km: &Keymap, adjust: String) {
    pairs.push((km.label(Action::Toggle), "Toggle"));
    pairs.push((adjust, "Adjust"));
}

/// The smallest body that gets the dashboard.
pub const MIN_W: u16 = 64;
pub const MIN_H: u16 = 20;

// The first two items never move; the rest follow `App::items()` (`Slots`, checked by a test).
pub(in crate::views) const VOLUME: usize = 0;
pub(in crate::views) const BRIGHTNESS: usize = 1;

/// Where the dashboard's items sit in `App::items()`: the keyboard backlight, Keep awake and Night
/// light are listed only when there is something to show.
struct Slots {
    kbd: Option<usize>,
    wifi: usize,
    bluetooth: usize,
    dnd: usize,
    keep_awake: Option<usize>,
    night: Option<usize>,
    profile: usize,
}

fn slots(app: &App) -> Slots {
    let items = app.items();
    let at = |item: Item| items.iter().position(|i| *i == item);
    let toggle = |id| at(Item::Toggle(id)).unwrap_or(usize::MAX);
    Slots {
        kbd: at(Item::Slider(SliderId::Kbd)),
        wifi: toggle(ToggleId::Wifi),
        bluetooth: toggle(ToggleId::Bluetooth),
        dnd: toggle(ToggleId::Dnd),
        keep_awake: at(Item::Toggle(ToggleId::KeepAwake)),
        night: at(Item::Toggle(ToggleId::NightLight)),
        profile: at(Item::Profile).unwrap_or(usize::MAX),
    }
}

/// The energy profile's item: after the last tile.
#[cfg(test)]
pub(in crate::views) fn profile_index(app: &App) -> usize {
    slots(app).profile
}

/// A tile at least this wide puts its state beside the label and a subtitle under it; a narrower
/// one stacks the label over the glyph and the state.
const WIDE_TILE: u16 = 24;

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The local wall-clock time the dashboard shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    pub day: u8,
    /// 0 = January.
    pub month: u8,
}

/// A field of the C library's `tm` as a byte, or None if it does not fit (a value the library
/// should never give).
pub(in crate::views) fn small(value: libc::c_int) -> Option<u8> {
    u8::try_from(value).ok()
}

impl LocalTime {
    /// Now, in the local time zone; `None` when the C library cannot tell.
    pub fn now() -> Option<LocalTime> {
        // SAFETY: time(NULL) reads the clock; localtime_r writes only into the zeroed `tm` owned here.
        let tm = unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return None;
            }
            tm
        };
        Some(LocalTime {
            hour: small(tm.tm_hour)?,
            minute: small(tm.tm_min)?,
            weekday: small(tm.tm_wday)?,
            day: small(tm.tm_mday)?,
            month: small(tm.tm_mon)?,
        })
    }
}

/// Whether a body of this size gets the dashboard (`MIN_W` by `MIN_H` at least).
pub fn fits(body: Rect) -> bool {
    body.width >= MIN_W && body.height >= MIN_H
}

/// The greeting for an hour of the day: morning from 5 to 11, afternoon from 12 to 17, else evening.
pub fn greeting(hour: u8) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// `"2 connections · 1 device · Balanced"`; the profile left out while the profiles are not ready.
pub fn summary(app: &App) -> String {
    let links = app.data.network.ready().map_or(0, |n| n.active.len());
    let devices = app.data.bluetooth.ready().map_or(0, |b| b.connected.len());
    let mut s = format!("{} · {}", plural(links, "connection", "connections"), plural(devices, "device", "devices"));
    if let Some(p) = app.data.profiles.ready() {
        s.push_str(" · ");
        s.push_str(&profile_label(&p.active));
    }
    s
}

/// Heights of the dashboard's bands; the lists take what is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bands {
    hero: u16,
    cards: u16,
    /// Blank rows after the cards, then after the tiles.
    gap1: u16,
    tiles: u16,
    gap2: u16,
}

#[derive(Clone, Copy)]
enum Grow {
    Hero,
    Cards,
    Gap1,
    Tiles,
    Gap2,
}

/// At `MIN_H`: a 4-row clock, 7-row cards, 4-row tiles and 5 rows of lists. Each row more goes, in
/// this order, to the cards (their ticks, then the hint), a gap, the tiles, the clock's top margin…
/// up to the spike's 5 / 11 / 7 at a 30-row body; any further row grows the lists.
fn bands(height: u16) -> Bands {
    use Grow::*;
    const ORDER: [Grow; 10] = [Cards, Gap1, Cards, Tiles, Gap2, Hero, Cards, Tiles, Cards, Tiles];
    let mut b = Bands { hero: 4, cards: 7, gap1: 0, tiles: 4, gap2: 0 };
    for g in ORDER.iter().take(usize::from(height.saturating_sub(MIN_H))) {
        match g {
            Hero => b.hero += 1,
            Cards => b.cards += 1,
            Gap1 => b.gap1 += 1,
            Tiles => b.tiles += 1,
            Gap2 => b.gap2 += 1,
        }
    }
    b
}

/// Draws the dashboard in `body`: the clock, the three cards, the three or four tiles, then the two lists if
/// four rows are left for them. Each card and tile adds its clickable region to `hits`.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, now: Option<LocalTime>) {
    let th = &app.theme;
    let b = bands(body.height);
    let hero = Rect::new(body.x, body.y, body.width, b.hero);
    clock(buf, hero, app, now);
    let y1 = hero.bottom();
    let cards = split(Rect::new(body.x, y1, body.width, b.cards), 3);
    slider_card(buf, cards[0], app, VOLUME, SliderId::Volume, " 󰕾 Volume ", th.blue, hits);
    let at = slots(app);
    match at.kbd {
        Some(kbd) => backlight_card(buf, cards[1], app, kbd, hits),
        None => slider_card(buf, cards[1], app, BRIGHTNESS, SliderId::Brightness, " 󰃠 Brightness ", th.yellow, hits),
    }
    profile_card(buf, cards[2], app, at.profile, hits);
    let y2 = y1 + b.cards + b.gap1;
    let n = 3 + u16::from(at.keep_awake.is_some()) + u16::from(at.night.is_some());
    let row = Rect::new(body.x, y2, body.width, b.tiles);
    // Five tiles are too tight to share the row equally: each first gets what its label needs.
    let tiles = if n == 5 { split_by_label(row) } else { split(row, n) };
    let ssid = wifi_name(app);
    let device = first_device_name(app);
    let wifi = TileSpec { i: at.wifi, id: ToggleId::Wifi, glyph: "󰖩", hue: th.cyan, detail: ssid };
    let bluetooth = TileSpec { i: at.bluetooth, id: ToggleId::Bluetooth, glyph: "󰂯", hue: th.purple, detail: device };
    let until = dnd_until(app);
    let dnd = TileSpec { i: at.dnd, id: ToggleId::Dnd, glyph: "󰂛", hue: th.red, detail: until.as_deref() };
    tile(buf, tiles[0], app, wifi, hits);
    tile(buf, tiles[1], app, bluetooth, hits);
    tile(buf, tiles[2], app, dnd, hits);
    if let Some(i) = at.keep_awake {
        let keep_awake = TileSpec { i, id: ToggleId::KeepAwake, glyph: "󰅶", hue: th.orange, detail: None };
        tile(buf, tiles[3], app, keep_awake, hits);
    }
    if let Some(i) = at.night {
        let night = TileSpec { i, id: ToggleId::NightLight, glyph: "󰖔", hue: th.blue, detail: None };
        tile(buf, tiles[usize::from(n) - 1], app, night, hits);
    }
    let y3 = y2 + b.tiles + b.gap2;
    if y3 + 4 <= body.bottom() {
        let lists = split(Rect::new(body.x, y3, body.width, body.bottom() - y3), 2);
        connections_card(buf, lists[0], app);
        devices_card(buf, lists[1], app);
    }
}

/// `until HH:MM` while a timed do-not-disturb is on: the tile's subtitle.
fn dnd_until(app: &App) -> Option<String> {
    let (h, m) = crate::app::home::dnd_end_hm(app.data.dnd.ready()?)?;
    Some(format!("until {h:02}:{m:02}"))
}

/// The name of the active Wi-Fi connection, if the network data is read and one is active.
fn wifi_name(app: &App) -> Option<&str> {
    let Loadable::Ready(network) = &app.data.network else { return None };
    for connection in &network.active {
        if connection.kind == "Wi-Fi" {
            return Some(connection.name.as_str());
        }
    }
    None
}

/// The name of the first connected Bluetooth device, if the data is read and one is connected.
fn first_device_name(app: &App) -> Option<&str> {
    let Loadable::Ready(bluetooth) = &app.data.bluetooth else { return None };
    match bluetooth.connected.first() {
        Some(device) => Some(device.name.as_str()),
        None => None,
    }
}

/// `n` columns of equal width in `r`, one cell apart; the last takes the remainder.
fn split(r: Rect, n: u16) -> Vec<Rect> {
    let w = r.width.saturating_sub(n - 1) / n;
    (0..n)
        .map(|k| {
            let x = r.x + k * (w + 1);
            let w = if k == n - 1 { r.right().saturating_sub(x) } else { w };
            Rect::new(x, r.y, w, r.height)
        })
        .collect()
}

/// Five tiles in `r`, one cell apart, each as wide as its label and two cells of margin (at least
/// ten), the spare cells shared out (the first tile, the network's, gives way when short).
fn split_by_label(r: Rect) -> Vec<Rect> {
    let needs: Vec<u16> = [ToggleId::Wifi, ToggleId::Bluetooth, ToggleId::Dnd, ToggleId::KeepAwake, ToggleId::NightLight]
        .into_iter()
        .map(|id| (width(crate::state::item::toggle_id::toggle_label(id)) + 2).max(10))
        .collect();
    let avail = r.width.saturating_sub(4);
    let total: u16 = needs.iter().sum();
    let spare = avail.saturating_sub(total) / 5;
    let short = total.saturating_sub(avail);
    let mut x = r.x;
    needs
        .iter()
        .enumerate()
        .map(|(k, need)| {
            let w = if k == 0 { need.saturating_sub(short) } else { *need } + spare;
            let w = if k == 4 { r.right().saturating_sub(x) } else { w };
            let tile = Rect::new(x, r.y, w, r.height);
            x += w + 1;
            tile
        })
        .collect()
}

/// The width of `s` in cells, counting one cell per character.
fn width(s: &str) -> u16 {
    u16::try_from(s.chars().count()).unwrap_or(u16::MAX)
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
#[allow(clippy::too_many_arguments)]
fn slider_card(buf: &mut Buffer, r: Rect, app: &App, i: usize, id: SliderId, title: &str, hue: Color, hits: &mut HitMap) {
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
fn backlight_card(buf: &mut Buffer, r: Rect, app: &App, kbd: usize, hits: &mut HitMap) {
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
fn profile_card(buf: &mut Buffer, r: Rect, app: &App, item: usize, hits: &mut HitMap) {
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

/// What a tile shows.
struct TileSpec<'a> {
    i: usize,
    id: ToggleId,
    glyph: &'a str,
    hue: Color,
    /// What is on (the network, the device), shown while on.
    detail: Option<&'a str>,
}

/// A tile: the glyph, the label and the state, in the tile's hue when on, with a subtitle and a
/// switch when it is wide and tall enough.
fn tile(buf: &mut Buffer, r: Rect, app: &App, t: TileSpec, hits: &mut HitMap) {
    let th = &app.theme;
    if r.height < 3 || r.width < 4 {
        return;
    }
    let focused = app.focus == t.i;
    let state = app.toggle_loadable(t.id);
    let on = matches!(state, Loadable::Ready(true));
    // On: the whole tile in its hue. Off: a quiet tile; under the line style, no fill at all.
    let fill = match (on, th.shape == Shape::Line) {
        (true, _) => t.hue,
        (false, true) => th.raised,
        (false, false) => th.pill,
    };
    let bg = ink::tile_fill(buf, r, fill, th.bg, th.shape);
    let r = if th.shape == Shape::Float { Rect::new(r.x, r.y, r.width - 1, r.height - 1) } else { r };
    // The focus: a frame in the hue around the tile's edge, on the page's background so it shows on
    // a filled tile too.
    // A 3-row tile (floating, in the 87 by 26 window) has no room for a bottom edge and a state row: its frame
    // stays open at the bottom so the glyph, name or state row is kept.
    let open = r.height < 4;
    if focused {
        let bt = if th.shape == Shape::Round { BorderType::Rounded } else { ink::frame(th.shape, true).0 };
        let sides = if open { Borders::ALL - Borders::BOTTOM } else { Borders::ALL };
        Block::bordered().borders(sides).border_type(bt).border_style(Style::default().fg(t.hue).bg(th.bg)).render(r, buf);
    }
    let look = TileLook::new(app, &t, state, bg);
    // The last row text may use: the frame's row is kept when focused.
    let last = r.bottom().saturating_sub(1 + u16::from(focused && !open));
    if r.width >= WIDE_TILE {
        tile_wide(buf, r, app, &t, &look, last);
    } else {
        tile_narrow(buf, r, &t, &look, last);
    }
    hits.push(r, Target::Item(t.i));
}

/// What a tile's text is made of: its state's word and the three styles, on the tile's fill.
struct TileLook {
    state: Loadable<bool>,
    on: bool,
    unknown: bool,
    label: &'static str,
    word: String,
    wstyle: Style,
    glyph_style: Style,
    label_style: Style,
    dim_style: Style,
}

impl TileLook {
    fn new(app: &App, t: &TileSpec, state: Loadable<bool>, bg: Color) -> TileLook {
        let th = &app.theme;
        let on = matches!(state, Loadable::Ready(true));
        let unknown = app.toggle_unknown(t.id);
        let (fg, dim) = match (on, bg != th.bg) {
            (true, true) => (th.on_accent, th.on_accent),
            (true, false) => (t.hue, th.muted),
            (false, _) => (th.fg, th.ink(th.muted, bg, 3.0)),
        };
        let (word, wstyle) = match &state {
            Loadable::Loading => ("…".to_string(), Style::default().fg(dim).bg(bg)),
            Loadable::Failed(e) => (format!("✗ {e}"), Style::default().fg(th.error).bg(bg)),
            Loadable::Ready(true) => ("ON".to_string(), Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)),
            Loadable::Ready(false) if unknown => ("·".to_string(), Style::default().fg(dim).bg(bg)),
            Loadable::Ready(false) => ("off".to_string(), Style::default().fg(dim).bg(bg)),
        };
        TileLook {
            on,
            unknown,
            label: crate::state::item::toggle_id::toggle_label(t.id),
            word,
            wstyle,
            glyph_style: Style::default().fg(if on { fg } else { th.ink(t.hue, bg, 3.0) }).bg(bg),
            label_style: Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            dim_style: Style::default().fg(dim).bg(bg),
            state,
        }
    }
}

/// A wide tile: glyph, label and state on one row; a subtitle under them; a switch at the foot.
/// `last` is the last row text may use.
fn tile_wide(buf: &mut Buffer, r: Rect, app: &App, t: &TileSpec, look: &TileLook, last: u16) {
    let y = r.y + 1;
    let x = r.x + 2;
    let word = if matches!(look.state, Loadable::Failed(_)) { "✗" } else { &look.word };
    let wx = r.right().saturating_sub(width(word) + 2);
    put(buf, r, x, y, t.glyph, look.glyph_style);
    put(buf, r, x + 2, y, &truncate(look.label, usize::from(wx.saturating_sub(x + 3))), look.label_style);
    put(buf, r, wx, y, word, look.wstyle);
    let toggle_key = app.keymap.label(Action::Toggle);
    let sub = match (&look.state, t.detail) {
        (Loadable::Ready(true), Some(d)) => Some(d.to_string()),
        (Loadable::Ready(true), None) => Some("active".to_string()),
        (Loadable::Failed(e), _) => Some(e.clone()),
        (Loadable::Ready(false), _) if !toggle_key.is_empty() => Some(format!("{toggle_key} to turn on")),
        _ => None,
    };
    let sy = if r.height >= 5 { r.y + 3 } else { r.y + 2 };
    // The subtitle is drawn only if its row is not below the last row text may use.
    if let Some(sub) = sub
        && sy <= last
    {
        put(buf, r, x + 2, sy, &truncate(&sub, usize::from(r.width.saturating_sub(6))), look.dim_style);
    }
    if r.height >= 6 && !look.unknown {
        let (sw, sstyle) = if look.on { ("━━━━━●", look.label_style) } else { ("○┄┄┄┄┄", look.dim_style) };
        put(buf, r, r.right().saturating_sub(9), r.bottom() - 2, sw, sstyle);
    }
}

/// A narrow tile: the label alone on its row (so "Do not disturb" stays whole in the 87 by 26
/// window), then the glyph and what is on, or the state.
fn tile_narrow(buf: &mut Buffer, r: Rect, t: &TileSpec, look: &TileLook, last: u16) {
    let y = r.y + 1;
    let x = r.x + 1;
    put(buf, r, x, y, &truncate(look.label, usize::from(r.width.saturating_sub(2))), look.label_style);
    if y < last {
        put(buf, r, x, y + 1, t.glyph, look.glyph_style);
        let room = usize::from(r.width.saturating_sub(4));
        match (look.on, t.detail) {
            (true, Some(d)) => put(buf, r, x + 2, y + 1, &truncate(d, room), look.label_style.remove_modifier(Modifier::BOLD)),
            _ => put(buf, r, x + 2, y + 1, &truncate(&look.word, room), look.wstyle),
        };
    }
}

/// One list row: the glyph, the name, and the tag right-aligned when the whole name still fits
/// beside it (else the name alone, cut only when even that does not fit).
#[allow(clippy::too_many_arguments)]
fn list_row(buf: &mut Buffer, inner: Rect, y: u16, glyph: &str, hue: Color, name: &str, tag: &str, tag_style: Style, th: &Theme) {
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
fn connections_card(buf: &mut Buffer, r: Rect, app: &App) {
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
                list_row(buf, inner, y, glyph, hue, &c.name, &format!(" {} ", c.kind), tag, th);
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
fn devices_card(buf: &mut Buffer, r: Rect, app: &App) {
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
                list_row(buf, inner, y, "󰂱", th.purple, &d.name, "● connected", Style::default().fg(th.ok), th);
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

/// Columns the time takes in big digits at `scale`, with the cell after each glyph.
fn clock_width(scale: u16) -> u16 {
    4 * (3 * scale + 1) + scale + 1
}

/// The clock strip: the time in big digits, the date, the greeting and the summary beside it, a rule
/// under it. With no time, the summary alone.
pub(in crate::views) fn clock(buf: &mut Buffer, r: Rect, app: &App, now: Option<LocalTime>) {
    let th = &app.theme;
    // The digits' first row: a margin above them when the strip has 5 rows.
    let top = r.y + r.height.saturating_sub(4);
    let sum = summary(app);
    let bold = Style::default().fg(th.fg).add_modifier(Modifier::BOLD);
    let quiet = Style::default().fg(th.muted);
    // A thin rule under the strip, accent on its left third.
    let ry = r.bottom().saturating_sub(1);
    for k in 0..r.width {
        let c = if k < r.width / 3 { th.accent } else { th.raised };
        put(buf, r, r.x + k, ry, "─", Style::default().fg(c));
    }
    let Some(t) = now else {
        put(buf, r, r.x + 1, top + 1, &truncate(&sum, usize::from(r.width.saturating_sub(2))), quiet);
        return;
    };
    let day = DAYS[usize::from(t.weekday % 7)];
    let date = format!("{} {}", t.day, MONTHS[usize::from(t.month % 12)]);
    let hello = greeting(t.hour);
    // The first arrangement that fits: the date beside the digits and the greeting right-aligned, or
    // all three stacked beside them; two-cell pixels before one-cell ones.
    let (dw, hw, sw) = (width(day).max(width(&date)), width(hello), width(&sum));
    let mut scale = 1;
    let mut side = false;
    for (try_scale, try_side) in [(2, true), (1, true), (2, false)] {
        let dx = r.x + 1 + clock_width(try_scale) + 2;
        let need = if try_side { dw + 2 + hw.max(sw) + 1 } else { (width(day) + 1 + width(&date)).max(hw).max(sw) + 1 };
        if dx + need <= r.right() {
            scale = try_scale;
            side = try_side;
            break;
        }
    }
    let mut x = r.x + 1;
    for ch in format!("{:02}:{:02}", t.hour, t.minute).chars() {
        x += big_glyph(buf, r, x, top, ch, scale, Style::default().fg(th.accent)) + 1;
    }
    let dx = x + 2;
    if side {
        put(buf, r, dx, top, day, bold);
        put(buf, r, dx, top + 1, &date, quiet);
        let right = |w: u16| r.right().saturating_sub(w + 1).max(dx + dw + 2);
        put(buf, r, right(hw), top, hello, bold);
        put(buf, r, right(sw), top + 1, &sum, quiet);
    } else {
        let w = put(buf, r, dx, top, day, bold);
        put(buf, r, dx + w + 1, top, &date, quiet);
        put(buf, r, dx, top + 1, hello, bold);
        put(buf, r, dx, top + 2, &truncate(&sum, usize::from(r.right().saturating_sub(dx + 1))), quiet);
    }
}
