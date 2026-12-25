//! The Network tab's Shield section, drawn: its rows and one blocked device's line.
//! The rows are the switch, the blocked devices and the words of the states without devices.
//!
//! The items are `app/center/tabs/network/shield/mod.rs`'s; the rows find them by what they are (the switch, a
//! device's id), not by position, so the tab can grow items before them.
//!
//! Never:
//! - change the state: everything here reads the `App`;
//! - draw a section the daemon says is not configured.
//!
//! See: docs/features/control-center.md (Network).

use super::Row;
use crate::app::center::App;
use crate::app::center::tabs::network::shield::visible;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::ui::draw::{put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use alpheus_common::wire::shield::ShieldBody;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The words of the states that list no device (the quick panel's own).
const READING: &str = "Reading…";
const NONE_BLOCKED: &str = "No blocked device";
const CANNOT_LIST: &str = "Cannot list the devices";
const IS_OFF: &str = "Shield is off";

/// Adds the Shield section to `rows`, after the tab's other rows: nothing when it is hidden.
pub(crate) fn rows(app: &App, rows: &mut Vec<Row>) {
    let body = &app.data.shield;
    if !visible(body) {
        return;
    }
    rows.push(Row::Blank);
    let body = match body {
        Loadable::Loading => {
            rows.push(Row::Heading("Shield"));
            return rows.push(Row::Text(READING.into()));
        }
        Loadable::Failed(e) => {
            rows.push(Row::Heading("Shield"));
            return rows.push(Row::Error(e.clone()));
        }
        Loadable::Ready(b) => b,
    };
    let items = app.items();
    let at = |wanted: &Item| items.iter().position(|i| i == wanted);
    if let Some(i) = at(&Item::Toggle(ToggleId::Shield)) {
        rows.push(Row::Item(i));
    }
    match body {
        ShieldBody::Unknown => {}
        ShieldBody::Off => rows.push(Row::Text(IS_OFF.into())),
        ShieldBody::Unlisted => rows.push(Row::Text(CANNOT_LIST.into())),
        ShieldBody::Listed(devices) if devices.is_empty() => rows.push(Row::Text(NONE_BLOCKED.into())),
        ShieldBody::Listed(devices) => {
            for d in devices {
                if let Some(i) = at(&Item::ShieldDevice(d.id)) {
                    rows.push(Row::Item(i));
                }
            }
        }
    }
}

/// Draws the line of the blocked device `id` on row `y` (item `i`): `vid:pid  name`, the whole row
/// clickable (Enter and a click allow it).
// It takes more arguments than clippy's default limit allows.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub(crate) fn draw_device(
    buf: &mut Buffer,
    body: Rect,
    y: u16,
    i: usize,
    id: u32,
    focused: bool,
    app: &App,
    hits: &mut HitMap,
    rail: bool,
) {
    let Loadable::Ready(ShieldBody::Listed(devices)) = &app.data.shield else { return };
    let Some(d) = devices.iter().find(|d| d.id == id) else { return };
    let th = &app.theme;
    let style = if focused && !rail { Style::default().fg(th.accent).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.fg) };
    let x = body.x + 4;
    let room = usize::from(body.right().saturating_sub(x));
    put(buf, body, x, y, &truncate(&format!("{}  {}", d.vid_pid, d.name), room), style);
    hits.push(Rect::new(body.x, y, body.width, 1), Target::Item(i));
}
