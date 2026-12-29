//! `BtScope`, what the quick panel's Bluetooth reading covers.

use crate::panel_scope::PanelScope;

/// What the quick panel's Bluetooth reading covers: asked by the loop
/// through `sources::dbus::bt::BtTap`, read by the D-Bus thread. `Row`: the adapter (powered,
/// blocked); `Detail`: the Bluetooth detail is open, the paired devices and the ones seen nearby too.
pub type BtScope = PanelScope;
