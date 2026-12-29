//! The Bluetooth rules the control center and the bar's panel both apply, decided once.
//!
//! The center speaks `bluetoothctl`, the panel BlueZ over D-Bus. Each side keeps its own transport and its own data.
//!
//! Never: read a device, run a command or name a transport.
//!
//! See: docs/features/control-center.md (Bluetooth), docs/decisions.md.

/// What BlueZ calls an adapter that rfkill holds off (`PowerState`).
const BLOCKED: &str = "off-blocked";

/// The BlueZ error of a connect to a device that is already connected.
const ALREADY_CONNECTED: &str = "org.bluez.Error.AlreadyConnected";

/// What powering the adapter asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerPlan {
    /// Power it on or off as asked.
    Set(bool),
    /// `rfkill unblock bluetooth`, then power it on once it is unblocked.
    UnblockThenOn,
}

/// Whether BlueZ's `PowerState` says rfkill holds the adapter off.
pub fn adapter_blocked(power_state: &str) -> bool {
    power_state == BLOCKED
}

/// A blocked adapter is unblocked first, then powered on (the panel's Space, whatever it was asked);
/// anything else is a plain switch.
pub fn power_plan(on: bool, blocked: bool) -> PowerPlan {
    if blocked { PowerPlan::UnblockThenOn } else { PowerPlan::Set(on) }
}

/// Whether a connect's failure only says the device is already connected: that counts as done.
pub fn connect_already_done(failure: &str) -> bool {
    failure.contains(ALREADY_CONNECTED)
}

/// After a pairing's trust, a connect follows unless the pairing already connected the device.
pub fn connect_after_pairing(connected: bool) -> bool {
    !connected
}

/// The name part of the sort: any case.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// The sort key of a paired device: the connected ones first, then by name in any case. A side
/// that has a tie-break of its own (the panel: the object path) appends it.
pub fn paired_key(connected: bool, name: &str) -> (bool, String) {
    (!connected, name_key(name))
}
