//! The Bluetooth tab's rows and its shortcut hints (the shortcut bar, or the keycaps row in the rail).
//!
//! `row::render` draws the rows this file lists; the items themselves come from
//! `app/center/tabs/bluetooth.rs`, and a switch or a button is drawn by the shared item drawing in `row.rs`,
//! like the other item tabs. A paired device is an item between the two, drawn here.
//!
//! Never:
//! - change the state: everything here reads the `App` and fills a list of rows;
//! - run a tool or read a clock.
//!
//! See: docs/features/control-center.md.

use crate::app::center::App;
use crate::app::center::tabs::bluetooth::{busy_word, devices};
use crate::input::keymap::Keymap;
use crate::look::shape::Shape;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::row::Row;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Adds the Bluetooth tab's rows to `rows`: the Bluetooth switch, the "Paired devices" heading with
/// one row per device that passes the search (an item each), then the "Pair a device" button.
///
/// The switch is the first item and the button the last (`items` in `app/center/tabs/bluetooth.rs`); the
/// devices are the items between them, in the same order. A list that has not loaded shows `…`, a
/// failed read shows its error, an adapter that is off shows `Bluetooth is off`, and an empty list
/// shows `none`.
pub(crate) fn rows(app: &App, rows: &mut Vec<Row>) {
    rows.push(Row::Item(0));
    rows.push(Row::Blank);
    rows.push(Row::Heading("Paired devices"));
    match (&app.data.bluetooth, &app.data.paired) {
        (Loadable::Failed(e), _) | (_, Loadable::Failed(e)) => rows.push(Row::Error(e.clone())),
        (Loadable::Loading, _) | (_, Loadable::Loading) => rows.push(Row::Text("…".into())),
        (Loadable::Ready(b), _) if !b.powered => rows.push(Row::Text("Bluetooth is off".into())),
        (Loadable::Ready(_), Loadable::Ready(_)) => {
            let list = devices(app);
            if list.is_empty() {
                rows.push(Row::Text("none".into()));
            }
            rows.extend((1..=list.len()).map(Row::Item));
        }
    }
    rows.push(Row::Blank);
    rows.push(Row::Item(app.items().len() - 1));
}

/// A paired device's row: the name, its address, and `connected` when it is. The classic layout
/// writes the address in parentheses; under the rail the line starts with a glyph and the name is
/// padded to 24.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub fn draw_device(buf: &mut Buffer, body: Rect, y: u16, i: usize, mac: &str, focused: bool, app: &App, hits: &mut HitMap, rail: bool) {
    let th = &app.theme;
    let Some((d, connected)) = devices(app).into_iter().find(|(d, _)| d.mac == mac) else { return };
    let lx = body.x + 2;
    let label = if focused && !rail { Style::default().fg(th.accent).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.fg) };
    let under = if rail && focused && th.shape != Shape::Line { th.selection } else { th.bg };
    hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
    let text = if rail { format!("󰂱  {:<24} {}", d.name, d.mac) } else { format!("{}  ({})", d.name, d.mac) };
    let w = put(buf, body, lx, y, &truncate(&text, usize::from(body.width.saturating_sub(2))), label);
    if let Some(word) = busy_word(app, mac) {
        put(buf, body, lx.saturating_add(w + 2), y, word, Style::default().fg(th.ink(th.muted, under, 3.0)));
    } else if connected {
        put(buf, body, lx.saturating_add(w + 2), y, "connected", Style::default().fg(th.ink(th.accent, under, 4.5)));
    }
}

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab: switch Bluetooth,
/// connect or disconnect the device under the cursor or open the pairing tool, and search the devices.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    if let Some(Item::BtDevice(mac)) = app.focused() {
        let connected = devices(app).into_iter().any(|(d, c)| c && d.mac == mac);
        pairs.push((km.label(Action::Activate), if connected { "Disconnect" } else { "Connect" }));
    } else {
        pairs.push((km.label(Action::Toggle), "Toggle"));
        pairs.push((km.label(Action::Activate), "Open"));
    }
    pairs.push((km.label(Action::Search), "Search"));
}
