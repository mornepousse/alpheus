//! The Bluetooth tab's items: the Bluetooth switch, the paired devices, and the button that opens
//! the Bluetooth tool.
//!
//! Three things live in `mod.rs` and `state/`, each because another place uses it too:
//! - the Bluetooth switch (`ToggleId::Bluetooth`, changed by `App::toggle`): Home has the same
//!   switch (`home::items`);
//! - the Bluetooth data (`App::data.bluetooth`, read by the worker as `Domain::Bluetooth`): Home
//!   reads that domain too (its row in `state/tab_spec.rs`);
//! - the opening of the external tool (`Command::Open`, `App::external_argv`): the palette's
//!   "Pair a device" entry (`palette_entries`) and Sound's mixer button run the same command.
//!
//! This file holds only what is the Bluetooth tab's own: its list of items (the paired devices) and
//! what Enter does on one.
//!
//! Never:
//! - run a tool: `bluetoothctl` (the lists, `connect`, `disconnect`) is run by the worker, and the pairing tool (`bluetui` by default)
//!   by `run/tools/`;
//! - draw anything: `views/bluetooth.rs` draws the tab from the same items, in the same order.
//!
//! See: docs/features/control-center.md.

use crate::app::center::App;
use crate::backends::bluetooth::device::BtDevice;
use crate::run::worker::op::Op;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;

/// The paired devices the tab lists, as `(device, connected)`: connected first, then by name (the
/// read is already by name, any case: `paired_key`), those that pass the search. None while the adapter is off, the list
/// has not loaded or its read failed.
pub fn devices(app: &App) -> Vec<(&BtDevice, bool)> {
    let (Some(status), Some(paired)) = (app.data.bluetooth.ready().filter(|b| b.powered), app.data.paired.ready()) else {
        return Vec::new();
    };
    let mut list: Vec<(&BtDevice, bool)> =
        paired.iter().filter(|d| app.matches_search(&d.name)).map(|d| (d, status.connected.iter().any(|c| c.mac == d.mac))).collect();
    // A stable sort on the flag alone keeps each group in the read's order, by name (`paired_key`'s
    // rule, applied by the backend): no name is lowercased again on a redraw.
    list.sort_by_key(|(_, connected)| !connected);
    list
}

/// The focusable items of the Bluetooth tab, in the order they are drawn: the Bluetooth switch,
/// one row per paired device, then the "Pair a device" button (always the last item).
///
/// `views/bluetooth.rs` draws the switch first and the button last, and finds the devices by their
/// position between them.
pub(in crate::app) fn items(app: &App) -> Vec<Item> {
    let mut v = vec![Item::Toggle(ToggleId::Bluetooth)];
    v.extend(devices(app).into_iter().map(|(d, _)| Item::BtDevice(d.mac.clone())));
    v.push(Item::Button(Command::Open(External::Bluetooth)));
    v
}

/// Enter on a paired device: disconnects it when it is connected, else connects it. Nothing is
/// shown before the tool answers; the tab reads again after it.
pub(in crate::app) fn connect_toggle(app: &mut App, mac: &str) {
    let Some((_, connected)) = devices(app).into_iter().find(|(d, _)| d.mac == mac) else { return };
    if app.data.bt_busy.is_some() {
        return;
    }
    app.data.bt_busy = Some((mac.to_string(), !connected));
    app.send_op(Op::BtConnect { mac: mac.to_string(), on: !connected });
}

/// What the row of `mac` says while a connection runs on it.
pub fn busy_word(app: &App, mac: &str) -> Option<&'static str> {
    match &app.data.bt_busy {
        Some((m, on)) if m == mac => Some(if *on { "connecting…" } else { "disconnecting…" }),
        _ => None,
    }
}

/// The toast of a connection that worked: the device's name, as the tab shows it.
pub(in crate::app) fn connect_message(app: &App, mac: &str, on: bool) -> String {
    let name = app.data.paired.ready().and_then(|l| l.iter().find(|d| d.mac == mac)).map_or("device", |d| d.name.as_str());
    format!("{}: {name}", if on { "Connected" } else { "Disconnected" })
}
