//! The rules the control center (`bluetoothctl`) and the bar's panel (BlueZ over D-Bus) both
//! apply to Bluetooth, decided once. Each side keeps its own transport and its own data.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_first_then_by_name_in_any_case() {
        let mut v = [(false, "alpha"), (true, "Zulu"), (false, "Bravo"), (true, "mike")];
        v.sort_by_cached_key(|(c, n)| paired_key(*c, n));
        assert_eq!(v.map(|(_, n)| n), ["mike", "Zulu", "alpha", "Bravo"]);
    }

    #[test]
    fn equal_names_tie_so_a_stable_sort_keeps_the_reader_order() {
        assert_eq!(paired_key(false, "Buds"), paired_key(false, "buds"));
        assert_ne!(paired_key(true, "buds"), paired_key(false, "buds"));
    }

    #[test]
    fn only_off_blocked_is_blocked() {
        assert!(adapter_blocked("off-blocked"));
        for other in ["on", "off", "off-enabling", "on-disabling", ""] {
            assert!(!adapter_blocked(other), "{other}");
        }
    }

    #[test]
    fn powering_on_a_blocked_adapter_unblocks_first() {
        assert_eq!(power_plan(true, true), PowerPlan::UnblockThenOn);
        assert_eq!(power_plan(true, false), PowerPlan::Set(true));
        assert_eq!(power_plan(false, false), PowerPlan::Set(false));
        assert_eq!(power_plan(false, true), PowerPlan::UnblockThenOn, "a blocked row is unblocked, powered or not");
    }

    #[test]
    fn an_already_connected_failure_is_done() {
        assert!(connect_already_done("Failed to connect: org.bluez.Error.AlreadyConnected\n"));
        assert!(connect_already_done("org.bluez.Error.AlreadyConnected"));
        assert!(!connect_already_done("Failed to connect: org.bluez.Error.Failed"));
        assert!(!connect_already_done(""));
    }

    #[test]
    fn a_pairing_connects_unless_it_already_did() {
        assert!(connect_after_pairing(false));
        assert!(!connect_after_pairing(true));
    }
}
