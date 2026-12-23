//! `Row`, one row of the quick panel, and which rows show (`shown`); their table is `table.rs`.
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use crate::layout::table::{ROWS, RowSpec, present};
use crate::panel::live::Live;
use crate::panel::quick::Quick;

/// One row of the panel. The declaration order is the panel's top-to-bottom order, and `ROWS` is
/// indexed by the variant (`Row::spec`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Volume,
    /// The default sink's Bluetooth headset: Hi-Fi or call mode.
    Headset,
    Brightness,
    /// The keyboard backlight: right under the brightness, the last of the sliders.
    KbdBacklight,
    /// Airplane mode: first under the sliders' separator, right above the radios it switches.
    Airplane,
    /// The Wi-Fi: right under the airplane mode row.
    Wifi,
    /// The Bluetooth adapter: right under the Wi-Fi row.
    Bluetooth,
    /// The VPN: right under the Bluetooth row.
    Vpn,
    /// Shield mode: right under the VPN row.
    Shield,
    Mic,
    /// `Mixer…` (`[quick] mixer`): opens a terminal mixer, right under the microphone.
    Mixer,
    Dnd,
    Profile,
    /// The battery's charge limit and health: right under the power profile.
    Battery,
    KeepAwake,
    NightLight,
    Session,
}

impl Row {
    /// Its table row (`ROWS` is indexed by the variant).
    pub(super) fn spec(self) -> &'static RowSpec {
        &ROWS[self as usize]
    }

    /// For the log line "quick shown (rows: …)".
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    /// Its block: the sliders, the toggles, the session buttons (a 1 px line between two).
    pub(super) fn group(self) -> u8 {
        self.spec().group
    }
}

/// The rows shown, top to bottom.
pub fn shown(live: &Live, q: &Quick) -> Vec<Row> {
    ROWS.iter().map(|s| s.row).filter(|r| present(*r, live, q)).collect()
}
