//! The Home tab's items: two sliders, three or four switches and the energy profile.
//!
//! This tab has no state and no code of its own beyond its list of items. What the items do is
//! shared code in `mod.rs`: `App::adjust` moves the two sliders, `App::toggle` changes the three
//! or four switches, and `Command::SetProfile` changes the energy profile. Their data
//! (`App::data`) is read by the worker, and the tab's row in `tab.rs` says which domains and how
//! often.
//!
//! Never:
//! - run a tool: the worker runs `wpctl`, `brightnessctl`, `nmcli` and the others;
//! - draw anything: `ui/home.rs` draws the dashboard and `ui/tabs.rs` the rows, from these items,
//!   and both find an item by its position in this list (`ui/home.rs` names the positions).
//!
//! See: docs/features/control-center.md.

use super::{Item, SliderId, ToggleId};
use crate::backends::SessionCommands;

/// The focusable items of the Home tab, in the order they are drawn: volume, brightness, Wi-Fi,
/// Bluetooth, do not disturb, keep awake (only when bar.toml's `[quick] keep_awake` has a
/// `toggle`), the energy profile.
pub(super) fn items(session: &SessionCommands) -> Vec<Item> {
    let mut v = vec![
        Item::Slider(SliderId::Volume),
        Item::Slider(SliderId::Brightness),
        Item::Toggle(ToggleId::Wifi),
        Item::Toggle(ToggleId::Bluetooth),
        Item::Toggle(ToggleId::Dnd),
    ];
    if session.keep_awake.is_some() {
        v.push(Item::Toggle(ToggleId::KeepAwake));
    }
    v.push(Item::Profile);
    v
}

/// A configured Keep awake: the test apps show its tile, so every Home snapshot keeps it.
#[cfg(test)]
pub(crate) fn test_keep_awake() -> crate::backends::KeepAwake {
    crate::backends::KeepAwake { toggle: vec!["keep-awake-test".into()], state: String::new() }
}
