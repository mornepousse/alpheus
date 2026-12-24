//! The Network tab's items: the Wi-Fi switch and the button that opens the network tool.
//!
//! Three things live in `mod.rs` and `state/`, each because another place uses it too:
//! - the Wi-Fi switch (`ToggleId::Wifi`, changed by `App::toggle`): Home has the same switch
//!   (`home::items`);
//! - the network data (`App::data.network`, read by the worker as `Domain::Network`): Home reads
//!   that domain too (its row in `state/tab_spec.rs`);
//! - the opening of the external tool (`Command::Open`, `App::external_argv`): the palette's
//!   "Choose a network" entry (`palette_entries`) and Sound's mixer button run the same command.
//!
//! This file holds only what is the Network tab's own, its list of items.
//!
//! Never:
//! - run a tool: `nmcli` is run by the worker, and the network tool (`nmtui` by default) by
//!   `run/tools/`;
//! - draw anything: `views/network/mod.rs` draws the tab from the same items, in the same order.
//!
//! See: docs/features/control-center.md.

mod airplane;
pub(crate) mod shield;
mod vpn;
pub(crate) mod wifi;

use crate::app::center::App;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;

/// The focusable items of the Network tab, in the order they are drawn: the airplane switch (when
/// listed), the Wi-Fi switch, the "Choose a network" button, the VPN profiles (when there are any), the
/// Shield section's items (`shield::items`) and the "Edit connections" button.
///
/// `views/network/mod.rs` finds each by its kind, never by a fixed position.
pub(in crate::app) fn items(app: &App) -> Vec<Item> {
    let mut v = Vec::new();
    if app.airplane_shown() {
        v.push(Item::Toggle(ToggleId::Airplane));
    }
    v.push(Item::Toggle(ToggleId::Wifi));
    v.extend(app.wifi_items());
    v.extend(app.vpn_items());
    v.extend(shield::items(&app.data.shield));
    v.push(Item::Button(Command::Open(External::Connections)));
    v
}

#[cfg(test)]
mod tests;
