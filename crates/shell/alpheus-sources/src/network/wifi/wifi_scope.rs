//! `WifiScope`, what the quick panel's Wi-Fi reading covers.

use crate::panel_scope::PanelScope;

/// What the quick panel's Wi-Fi reading covers, through
/// `sources::dbus::wifi::WifiTap`. `Row`: the radio, the Wi-Fi device and the access point it is on;
/// `Detail`: the detail is open or a connection is under way, every access point and the saved
/// profiles too, and their signals followed.
/// Names only: `WifiScope` and `BtScope` are one type, the compiler does not tell them apart.
pub type WifiScope = PanelScope;
