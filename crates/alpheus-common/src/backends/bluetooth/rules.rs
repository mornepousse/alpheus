//! The rules the control center (`bluetoothctl`) and the bar's panel (BlueZ over D-Bus) both
//! apply to Bluetooth, decided once. Each side keeps its own transport and its own data.
//!
//! Never: read a device, run a command or name a transport.
//!
//! See: docs/features/control-center.md (Bluetooth), docs/decisions.md.

/// The sort key of a paired device: the connected ones first, then by name in any case. A side
/// that has a tie-break of its own (the panel: the object path) appends it.
pub fn paired_key(connected: bool, name: &str) -> (bool, String) {
    (!connected, name.to_lowercase())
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
}
