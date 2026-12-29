//! `Item`, what can be focused in a tab.

pub mod slider_id;
pub mod toggle_id;

use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::state::intent::command::Command;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::ToggleId;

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
    /// A row of the Settings tab.
    Setting(SettingItem),
}
