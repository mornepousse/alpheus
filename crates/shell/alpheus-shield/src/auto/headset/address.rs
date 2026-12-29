//! A Bluetooth headset's address, read from the default sink's node name.

use alpheus_sources::sound::sound_state::SoundState;

/// The Bluetooth address of a PipeWire output node, `bluez_output.AA_BB_CC_DD_EE_FF.<anything>`,
/// the hex digits in either case. Any other node gives `None`.
pub fn bt_address(node: &str) -> Option<[u8; 6]> {
    let rest = node.strip_prefix("bluez_output.")?;
    let (address, after) = (rest.get(..17)?, rest.get(17..)?);
    if !after.starts_with('.') {
        return None;
    }
    let mut out = [0u8; 6];
    let mut parts = address.split('_');
    for byte in &mut out {
        let part = parts.next().filter(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))?;
        *byte = u8::from_str_radix(part, 16).ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// The Bluetooth address of the default sink, if it is one.
pub(super) fn default_address(s: &SoundState) -> Option<[u8; 6]> {
    s.sink_name.as_ref().and_then(|n| bt_address(&n.node))
}

/// Whether the headset of `address`, which was the default, is really gone: its node went (the
/// default names none) or the batch that moved the default removed it. A default switched by hand
/// while the headset is connected is neither.
pub(super) fn gone(s: &SoundState, address: &[u8; 6]) -> bool {
    s.sink_name.is_none() || s.departed.as_deref().and_then(bt_address).as_ref() == Some(address)
}
