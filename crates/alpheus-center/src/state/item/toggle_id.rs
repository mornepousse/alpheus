//! `ToggleId`, which switch, and its label.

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

/// The name a toggle goes by, in its row, its toast and the palette.
pub fn toggle_label(id: ToggleId) -> &'static str {
    match id {
        ToggleId::Wifi => "Wi-Fi",
        ToggleId::Bluetooth => "Bluetooth",
        ToggleId::Dnd => "Do not disturb",
        ToggleId::KeepAwake => "Keep awake",
        ToggleId::Shield => "Shield",
        ToggleId::NightLight => "Night light",
        ToggleId::Airplane => "Airplane mode",
    }
}
