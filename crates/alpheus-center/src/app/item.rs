//! What a tab holds and what can be focused: the worker's data and the items.
//!
//! Never: read or draw anything.

use super::DiagItem;
use super::Loadable;
use super::SettingItem;
use super::VoiceItem;
use super::action::Command;
use super::worker::Update;
use crate::backends::{AudioStatus, BtDevice, BtStatus, DndState, NetStatus, Profiles, Volume, VpnProfile, WifiNetwork};
use crate::displays::Output;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::radios::rfkill::Airplane;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::shield::ShieldBody;
use alpheus_common::wire::voice::VoiceBody;

/// What the worker has read, one field per domain that the Home, Sound, Network, Bluetooth,
/// Displays and Voice tabs show.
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
    /// The Displays tab's night light row, as the daemon says it.
    pub night_auto: Loadable<NightBody>,
    /// The Bluetooth tab's paired devices, by name.
    pub paired: Loadable<Vec<BtDevice>>,
    /// The device a connect or disconnect is running on, and which: its row says so.
    pub bt_busy: Option<(String, bool)>,
    /// `Ready(None)`: no switch to show (`[quick] airplane = false`, or no radio): the row is hidden.
    pub airplane: Loadable<Option<Airplane>>,
    /// The saved VPN and WireGuard profiles (Network); none: the section is hidden.
    pub vpn: Loadable<Vec<VpnProfile>>,
    /// The Wi-Fi networks in range (Network), read when the tab is shown and after an action only.
    pub wifi: Loadable<Vec<WifiNetwork>>,
    /// Whether the connection is behind a captive portal (read with the Wi-Fi list).
    pub portal: Loadable<bool>,
    /// The Voice tab's settings, as the daemon states them (names only).
    pub voice: Loadable<VoiceBody>,
}

impl Data {
    /// Keeps a read that is only data for a field; any other update comes back to the app.
    pub(crate) fn store(&mut self, u: Update) -> Option<Update> {
        match u {
            Update::Volume(r) => self.volume = r.into(),
            Update::Brightness(r) => self.brightness = r.into(),
            Update::Network(r) => self.network = r.into(),
            Update::Bluetooth(r) => self.bluetooth = r.into(),
            Update::Paired(r) => self.paired = r.into(),
            Update::Dnd(r) => self.dnd = r.into(),
            Update::Kbd(r) => self.kbd = r.into(),
            Update::NightQuick(r) => self.night_quick = r.into(),
            Update::KeepAwake(r) => self.keep_awake = r.into(),
            Update::Profiles(r) => self.profiles = r.into(),
            Update::Audio(r) => self.audio = r.into(),
            Update::Battery(r) => self.battery = r.into(),
            Update::Shield(r) => self.shield = r.into(),
            Update::NightAuto(r) => self.night_auto = r.into(),
            Update::Airplane(r) => self.airplane = r.into(),
            Update::Vpn(r) => self.vpn = r.into(),
            Update::Wifi(r) => self.wifi = r.into(),
            Update::Portal(r) => self.portal = r.into(),
            Update::Voice(r) => self.voice = r.map_or_else(Loadable::Failed, Loadable::Ready),
            other => return Some(other),
        }
        None
    }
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
    /// The Network tab's airplane mode (the three radios, by `rfkill`).
    Airplane,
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
    /// A blocked USB device of the Network tab's Shield section, by the id of the daemon's listing.
    ShieldDevice(u32),
    /// A VPN or WireGuard profile of the Network tab, by uuid (Enter brings it up or down).
    Vpn(String),
    /// A Wi-Fi network of the Network tab, by its SSID bytes (Enter joins or leaves it).
    Wifi(Vec<u8>),
    /// `More…` under the Wi-Fi list: the network tool (`nmtui` by default) in the same window.
    WifiMore,
    /// `Share network`: the QR of the connected network, in the terminal's window.
    WifiShare,
    /// `Log in…`: the captive portal's page, opened by the daemon.
    WifiLogin,
    /// A row of the Voice tab.
    Voice(VoiceItem),
    /// A row of the Settings tab.
    Setting(SettingItem),
}
