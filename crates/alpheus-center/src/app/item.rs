//! What a tab holds and what can be focused: the worker's data and the items.
//!
//! Never: read or draw anything.

use super::DiagItem;
use super::Loadable;
use super::action::Command;
use crate::backends::{AudioStatus, BtStatus, DndState, NetStatus, Profiles, Volume};
use crate::displays::Output;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::shield::ShieldBody;

/// What the worker has read, one field per domain that the Home, Sound, Network, Bluetooth and
/// Displays tabs show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Data {
    pub volume: Loadable<Volume>,
    pub brightness: Loadable<u8>,
    pub network: Loadable<NetStatus>,
    pub bluetooth: Loadable<BtStatus>,
    pub dnd: Loadable<DndState>,
    /// `Ready(None)`: the state cannot be told (the tile shows `·`, never off).
    pub keep_awake: Loadable<Option<bool>>,
    /// `Ready(None)`: no keyboard backlight (the slider is not listed).
    pub kbd: Loadable<Option<Kbd>>,
    /// `[quick] night_light`, as `keep_awake`: `Ready(None)` shows `·`.
    pub night_quick: Loadable<Option<bool>>,
    pub profiles: Loadable<Profiles>,
    pub audio: Loadable<AudioStatus>,
    pub displays: Loadable<Vec<Output>>,
    /// The daemon's last battery reading (the Power tab's section).
    pub battery: Loadable<BatteryBody>,
    /// The daemon's Shield state and blocked devices (the Network tab's Shield section).
    pub shield: Loadable<ShieldBody>,
}

/// A slider: the default output's volume, the backlight, or one node of the Sound tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderId {
    Volume,
    Brightness,
    /// The keyboard backlight, over the LED's own levels.
    Kbd,
    Node(u32),
}

/// A switch with two states. Wi-Fi is on Home and on the Network tab, Bluetooth on Home and the
/// Bluetooth tab; Do not disturb, Keep awake and Night light are on Home only (no tab of their own).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToggleId {
    Wifi,
    Bluetooth,
    Dnd,
    KeepAwake,
    /// Shield mode, on the Network tab.
    Shield,
    NightLight,
}

/// Focusable element of the current tab (order = display order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Slider(SliderId),
    Toggle(ToggleId),
    Profile,
    Button(Command),
    /// Display profile bar (←/→ chooses, Enter applies).
    DisplayProfiles,
    /// A display output, by connector.
    Output(String),
    /// A row of the Diag tab's overview.
    Diag(DiagItem),
    /// A blocked USB device of the Network tab's Shield section, by the id of the daemon's listing.
    ShieldDevice(u32),
}
