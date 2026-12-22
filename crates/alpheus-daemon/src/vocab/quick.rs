//! Where the quick panel opens, and the default input's name for `wpctl`.
//!
//! See: docs/features/quick-settings.md

/// wpctl's target for the default input.
pub const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";

/// Where the panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The first row: the bare verb.
    Top,
    /// The volume row: a click on the volume module, or `--quick sound`.
    Sound,
    /// The Wi-Fi detail, open at once (its list reads `…` until the state arrives): a click on the
    /// network module, or `--quick wifi`. Without a Wi-Fi device, the first row.
    Wifi,
    /// The Bluetooth row, its detail opened: a click on the Bluetooth
    /// module, or `--quick bluetooth`. Without a Bluetooth row, the first row.
    Bluetooth,
    /// The VPN detail, open at once (`…` until the state arrives): `--quick vpn`. Without a VPN
    /// profile, the first row.
    Vpn,
    /// The Shield detail: a click on the `shield` glyph, or `--quick shield`. Without the row, the
    /// first row.
    Shield,
    /// The Battery row, no detail: a click on the battery module, or `--quick battery`.
    Battery,
    /// The do-not-disturb detail: `--quick dnd`.
    Dnd,
}
