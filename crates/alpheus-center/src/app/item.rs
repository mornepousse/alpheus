//! What a tab holds and what can be focused: the worker's data and the items.
//!
//! Never: read or draw anything.

use super::DiagItem;
use super::Loadable;
use super::action::Command;
use crate::backends::{AudioStatus, BtDevice, BtStatus, NetStatus, Profiles, Volume};
use crate::displays::Output;
use alpheus_common::wire::night::NightBody;

/// What the worker has read, one field per domain that the Home, Sound, Network, Bluetooth and
/// Displays tabs show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Data {
    pub volume: Loadable<Volume>,
    pub brightness: Loadable<u8>,
    pub network: Loadable<NetStatus>,
    pub bluetooth: Loadable<BtStatus>,
    pub dnd: Loadable<bool>,
    /// `Ready(None)`: the state cannot be told (the tile shows `·`, never off).
    pub keep_awake: Loadable<Option<bool>>,
    pub profiles: Loadable<Profiles>,
    pub audio: Loadable<AudioStatus>,
    pub displays: Loadable<Vec<Output>>,
    /// The Displays tab's night light row, as the daemon says it.
    pub night_auto: Loadable<NightBody>,
    /// The Bluetooth tab's paired devices, by name.
    pub paired: Loadable<Vec<BtDevice>>,
    /// The device a connect or disconnect is running on, and which: its row says so.
    pub bt_busy: Option<(String, bool)>,
}

/// A slider: the default output's volume, the backlight, or one node of the Sound tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderId {
    Volume,
    Brightness,
    Node(u32),
}

/// A switch with two states. Wi-Fi is on Home and on the Network tab, Bluetooth on Home and the
/// Bluetooth tab; Do not disturb and Keep awake are on Home only (no tab of their own).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToggleId {
    Wifi,
    Bluetooth,
    Dnd,
    KeepAwake,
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
    /// The Displays tab's night light row (←/→ cycles auto, on, off).
    NightLight,
    /// A paired Bluetooth device, by address (Enter connects or disconnects).
    BtDevice(String),
    /// A row of the Diag tab's overview.
    Diag(DiagItem),
}
