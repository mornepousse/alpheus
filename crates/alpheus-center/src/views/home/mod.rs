//! The Home tab as a dashboard: a clock, a greeting, a card per setting, tiles, connections and devices.
//! The clock is in block digits with the date, the greeting has a one-line
//! summary; there are three or four tiles.
//!
//! The cards are volume and brightness (big digits and a gauge) and the energy profiles; the tiles
//! are Wi-Fi, Bluetooth, do not disturb and, when bar.toml configures it, keep awake, filled with
//! their hue when on. Each domain keeps its hue (sound blue, brightness yellow, energy green, Wi-Fi
//! cyan, Bluetooth purple, do-not-disturb red, keep-awake orange). The six or seven items and their
//! order are `App::items()`'s (`app/center/tabs/home.rs`), so keys, the palette and the mouse work as on the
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

mod cards;
pub(super) mod clock;
pub mod local_time;
mod tile;

use crate::app::center::App;
use crate::input::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::state::intent::command::profile_label;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::ui::hit_map::HitMap;
use crate::ui::rail::plural;
use crate::views::home::cards::{backlight_card, connections_card, devices_card, profile_card, slider_card};
use crate::views::home::clock::clock;
use crate::views::home::local_time::LocalTime;
use crate::views::home::tile::tile;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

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

/// What a slider card shows: the item `i`, its slider, its title and hue.
struct SliderCard<'a> {
    i: usize,
    id: SliderId,
    title: &'a str,
    hue: Color,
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

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab; `adjust` is the label of the two adjust keys.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, km: &Keymap, adjust: String) {
    pairs.push((km.label(Action::Toggle), "Toggle"));
    pairs.push((adjust, "Adjust"));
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
    let volume = SliderCard { i: VOLUME, id: SliderId::Volume, title: " 󰕾 Volume ", hue: th.blue };
    let brightness = SliderCard { i: BRIGHTNESS, id: SliderId::Brightness, title: " 󰃠 Brightness ", hue: th.yellow };
    slider_card(buf, cards[0], app, volume, hits);
    let at = slots(app);
    match at.kbd {
        Some(kbd) => backlight_card(buf, cards[1], app, kbd, hits),
        None => slider_card(buf, cards[1], app, brightness, hits),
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
    let (h, m) = crate::app::center::tabs::home::dnd_end_hm(app.data.dnd.ready()?)?;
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
