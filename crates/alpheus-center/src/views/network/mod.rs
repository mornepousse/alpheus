//! The Network tab's rows and its shortcut hints (the shortcut bar, or the keycaps row in the rail).
//!
//! `row::render` draws the rows this file lists; the items themselves come from
//! `app/center/tabs/network/mod.rs`, and a switch or a button is drawn by the shared item drawing in `row.rs`,
//! like the other item tabs. This file adds the list of active connections between the two items.
//!
//! Never:
//! - change the state: everything here reads the `App` and fills a list of rows;
//! - run a tool or read a clock.
//!
//! See: docs/features/control-center.md.

use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::row::Row;

pub(crate) mod shield;
use crate::app::center::App;
use crate::app::center::tabs::network::wifi;
use crate::input::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::toggle_id::{ToggleId, toggle_label};
use crate::state::loadable::Loadable;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Adds the Network tab's rows to `rows`: the Wi-Fi switch, the "Active connections" heading with
/// one line per connection that passes the search, then the "Choose a network" and "Edit connections" buttons.
///
/// `rail` says the tab is drawn with the left rail (from 84 columns by 26 rows), where each line
/// starts with a glyph for the kind of connection, then the name (padded to 24), the kind (padded
/// to 10) and the device; the classic layout writes the kind first (padded to 10), then the name,
/// then the device in parentheses. A list that has not loaded shows `…`, a failed read shows its
/// error, and an empty one shows `none`.
pub(crate) fn rows(app: &App, rail: bool, rows: &mut Vec<Row>) {
    // Each item is found by its kind (`app/center/tabs/network/mod.rs` lists them in the order drawn).
    let items = app.items();
    let at = |want: &Item| items.iter().position(|i| i == want);
    if let Some(i) = at(&Item::Toggle(ToggleId::Airplane)) {
        rows.push(Row::Item(i));
    }
    rows.extend(at(&Item::Toggle(ToggleId::Wifi)).map(Row::Item));
    rows.push(Row::Blank);
    rows.push(Row::Heading("Active connections"));
    match &app.data.network {
        Loadable::Loading => rows.push(Row::Text("…".into())),
        Loadable::Failed(e) => rows.push(Row::Error(e.clone())),
        Loadable::Ready(n) => {
            let list: Vec<_> = n.active.iter().filter(|c| app.matches_search(&c.name)).collect();
            if list.is_empty() {
                rows.push(Row::Text("none".into()));
            }
            for c in list {
                rows.push(Row::Text(if rail {
                    let glyph = match c.kind.as_str() {
                        "Wi-Fi" => "󰖩",
                        "Ethernet" => "󰈀",
                        "WireGuard" | "VPN" => "󰦝",
                        _ => "󰛳",
                    };
                    format!("{glyph}  {:<24} {:<10} {}", c.name, c.kind, c.device)
                } else {
                    format!("{:<10} {}  ({})", c.kind, c.name, c.device)
                }));
            }
        }
    }
    rows.push(Row::Blank);
    wifi_rows(app, &items, rows);
    let vpn = vpn_rows(&items, rows);
    shield::rows(app, rows);
    if vpn || crate::app::center::tabs::network::shield::visible(&app.data.shield) {
        rows.push(Row::Blank);
    }
    rows.extend(at(&Item::Button(Command::Open(External::Connections))).map(Row::Item));
}

/// The airplane row when every radio is held off by a kill switch: its label and `hard blocked`.
// It takes more arguments than clippy's default limit allows.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub(crate) fn draw_hard_blocked(
    buf: &mut Buffer,
    body: Rect,
    y: u16,
    i: usize,
    app: &App,
    cols: (u16, u16),
    label: Style,
    hits: &mut HitMap,
) {
    hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
    put(buf, body, cols.0, y, toggle_label(ToggleId::Airplane), label);
    put(buf, body, cols.1, y, "hard blocked", Style::default().fg(app.theme.muted));
}

/// The Wi-Fi section: a heading, one row per network (or why there is none), then `More…`.
fn wifi_rows(app: &App, items: &[Item], rows: &mut Vec<Row>) {
    rows.push(Row::Heading("Wi-Fi networks"));
    let listed: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Wifi(_))).map(|(k, _)| k).collect();
    let off = matches!(&app.data.network, Loadable::Ready(n) if !n.wifi_enabled);
    match &app.data.wifi {
        _ if off => rows.push(Row::Text("Wi-Fi is off".into())),
        Loadable::Loading => rows.push(Row::Text("…".into())),
        Loadable::Failed(e) => rows.push(Row::Error(e.clone())),
        Loadable::Ready(_) if listed.is_empty() => rows.push(Row::Text("none".into())),
        Loadable::Ready(_) => rows.extend(listed.into_iter().map(Row::Item)),
    }
    for extra in [Item::WifiShare, Item::WifiLogin, Item::WifiMore] {
        rows.extend(items.iter().position(|i| *i == extra).map(Row::Item));
    }
}

/// The VPN section: a heading and one row per profile; nothing while there is none. Says whether it drew.
fn vpn_rows(items: &[Item], rows: &mut Vec<Row>) -> bool {
    let profiles: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Vpn(_))).map(|(k, _)| k).collect();
    if profiles.is_empty() {
        return false;
    }
    rows.push(Row::Blank);
    rows.push(Row::Heading("VPN"));
    rows.extend(profiles.into_iter().map(Row::Item));
    true
}

/// Draws a row of this tab's own kinds of item: the label from `lx`, the state from `vx`.
// It takes more arguments than clippy's default limit allows.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub(crate) fn draw_row(
    buf: &mut Buffer,
    body: Rect,
    y: u16,
    i: usize,
    item: &Item,
    app: &App,
    cols: (u16, u16),
    label: Style,
    hits: &mut HitMap,
) {
    let (lx, vx) = cols;
    let row = Rect::new(body.x, y, body.width, 1);
    hits.push(row, Target::Item(i));
    match item {
        Item::Vpn(uuid) => {
            let Some(p) = app.data.vpn.ready().and_then(|v| v.iter().find(|p| p.uuid == *uuid)) else { return };
            put(buf, body, lx, y, &truncate(&p.name, usize::from(vx.saturating_sub(lx)).saturating_sub(1)), label);
            let (text, fg) = if p.active { ("active", app.theme.ok) } else { ("off", app.theme.muted) };
            put(buf, body, vx, y, text, Style::default().fg(fg));
        }
        Item::Wifi(ssid) => {
            let Some(n) = app.data.wifi.ready().and_then(|v| v.iter().find(|n| n.ssid == *ssid)) else { return };
            let room = usize::from(vx.saturating_sub(lx)).saturating_sub(3);
            put(buf, body, lx, y, &format!("{} {}", if n.active { "●" } else { " " }, truncate(&wifi::label(&n.ssid), room)), label);
            let lock = if n.secured() { "󰌾" } else { " " };
            let tag = if n.active {
                "connected"
            } else if n.saved.is_some() {
                "saved"
            } else {
                ""
            };
            let muted = Style::default().fg(app.theme.muted);
            let x = vx + put(buf, body, vx, y, &format!("{} {lock} ", bars(n.signal)), Style::default().fg(app.theme.fg));
            put(buf, body, x, y, tag, muted);
        }
        Item::WifiMore | Item::WifiShare | Item::WifiLogin => {
            let style = if i == app.focus { app.theme.filled() } else { Style::default().fg(app.theme.accent) };
            let text = match item {
                Item::WifiShare => "[ Share network ]",
                Item::WifiLogin => "[ Log in… ]",
                _ => "[ More… ]",
            };
            put(buf, body, lx, y, text, style);
        }
        _ => {}
    }
}

/// "▂▄▆█", "▂▄▆_", "▂▄__", "▂___": 1 to 4 steps for 0–24, 25–49, 50–74 and 75–100 %.
fn bars(signal: u8) -> String {
    let steps = 1 + usize::from(signal >= 25) + usize::from(signal >= 50) + usize::from(signal >= 75);
    ['▂', '▄', '▆', '█'].iter().enumerate().map(|(k, c)| if k < steps { *c } else { '_' }).collect()
}

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab: switch Wi-Fi, open the network tool, and search
/// the connections.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, km: &Keymap) {
    pairs.push((km.label(Action::Toggle), "Toggle"));
    pairs.push((km.label(Action::Activate), "Open"));
    pairs.push((km.label(Action::Search), "Search"));
}
