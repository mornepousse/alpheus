//! Where the quick panel opens, and the default input's name for `wpctl`.
//!
//! See: docs/features/quick-settings.md

use std::fmt;
use std::time::Duration;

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

/// How long a list's entry shows `failed` after what ran on it failed.
pub const FAILED_SHOWN: Duration = Duration::from_secs(4);

/// What the night light's quick settings row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightRow {
    Auto,
    /// Held on until this minute of the day.
    OnUntil(u16),
    /// Held off until this minute of the day.
    OffUntil(u16),
    /// Another gamma client holds an output: alpheus does nothing.
    InUse,
}

impl fmt::Display for NightRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            NightRow::Auto => f.write_str("auto"),
            NightRow::InUse => f.write_str("in use"),
            NightRow::OnUntil(m) | NightRow::OffUntil(m) => write!(f, "{} until {:02}:{:02}", held(*self), m / 60, m % 60),
        }
    }
}

/// The word of a held state: `on` or `off`.
fn held(row: NightRow) -> &'static str {
    if matches!(row, NightRow::OnUntil(_)) { "on" } else { "off" }
}
