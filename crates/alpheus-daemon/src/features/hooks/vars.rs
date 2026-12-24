//! The variables a hook is handed: their names, the ones an event leaves unset, and how a value is cleaned.

use alpheus_base::text;

/// The most bytes of a value handed to a hook (a device or profile name).
pub const VALUE_MAX: usize = 255;

/// Every variable a hook may be given. One an event does not set is removed from the hook's
/// environment (`unset_for`), so an inherited one never passes for the event's.
pub const VARS: [&str; 18] = [
    "ALPHEUS_EVENT",
    "ALPHEUS_MODE",
    "ALPHEUS_DND",
    "ALPHEUS_CHARGE",
    "ALPHEUS_PERCENT",
    "ALPHEUS_POWER_PROFILE",
    "ALPHEUS_NETWORK",
    "ALPHEUS_LINK",
    "ALPHEUS_VPN",
    "ALPHEUS_BLUETOOTH",
    "ALPHEUS_DEVICE",
    "ALPHEUS_CAPTURE",
    "ALPHEUS_STATE",
    "ALPHEUS_DISPLAY_PROFILE",
    "ALPHEUS_SHIELD",
    "ALPHEUS_FAILED",
    "ALPHEUS_FAILED_SYSTEM",
    "ALPHEUS_FAILED_USER",
];

/// The names of `VARS` that `env` does not set.
pub fn unset_for(env: &[(&'static str, String)]) -> Vec<&'static str> {
    let mut unset = Vec::new();
    for var in VARS {
        let is_set = env.iter().any(|(name, _)| *name == var);
        if !is_set {
            unset.push(var);
        }
    }
    unset
}

/// Whether `s` is six hex pairs joined by `sep`.
fn six_hex_pairs(s: &str, sep: char) -> bool {
    let mut pairs = 0;
    for part in s.split(sep) {
        pairs += 1;
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
    }
    pairs == 6
}

/// Whether `s` is a Bluetooth address (six hex pairs joined by `:` or by `-`). An address is never
/// handed to a hook: what a hook gets holds no address (docs/decisions.md, "A hook's data reaches it through the
/// environment, never the arguments"), and a device with
/// no name of its own is shown by its address.
pub(super) fn address_like(s: &str) -> bool {
    six_hex_pairs(s, ':') || six_hex_pairs(s, '-')
}

/// `text::clean`, then at most `VALUE_MAX` bytes cut on a character boundary.
pub fn clean_value(s: &str) -> String {
    let mut value = text::clean(s);
    if value.len() > VALUE_MAX {
        // A cut in the middle of a character would not be valid text: step back to the start of
        // that character. Index 0 is always a boundary, so this ends.
        let mut end = VALUE_MAX;
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        value.truncate(end);
    }
    value
}
