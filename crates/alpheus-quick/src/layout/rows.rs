//! The quick panel's rows and lines: which rows exist (`Row`; their table is `table.rs`), which show (`shown`),
//! and the lines drawn (`Line`, `lines`).
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use crate::layout::table::{ROWS, RowSpec, present};
use crate::panel::quick::Quick;
use crate::panel::types::Live;
use alpheus_config::config::QuickConfig;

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
    fn group(self) -> u8 {
        self.spec().group
    }
}

impl<'a> Live<'a> {
    /// Nothing read yet: no row but the ones `config` alone shows. A test names the parts it needs.
    pub fn bare(config: &'a QuickConfig) -> Live<'a> {
        Live {
            sound: None,
            dnd: None,
            dnd_end: None,
            profile: None,
            config,
            bluetooth: None,
            shield: None,
            battery: None,
            charge_limit: None,
            night: None,
            session_builtins: true,
            session_countdown: 0,
            portal: Default::default(),
        }
    }
}

/// One line of the panel as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Row(Row),
    /// A blank row the painter draws as a 1 px line.
    Separator,
    /// The outputs detail's "‹ Outputs".
    Header,
    /// The n-th of `Quick::sinks`.
    Sink(usize),
    /// The Wi-Fi detail's "‹ Wi-Fi".
    WifiHeader,
    /// The n-th of the Wi-Fi detail's networks (`Wifi::networks`).
    Network(usize),
    /// "Wi-Fi is off", "Searching…", "No networks".
    WifiNote(&'static str),
    /// "Log in…": the Wi-Fi detail's captive portal row.
    PortalLogin,
    /// "More…" (`[quick] wifi_more`).
    WifiMore,
    /// The Wi-Fi detail's password field, under its network.
    Password,
    /// The Bluetooth detail's "‹ Bluetooth" (selectable: Space powers the adapter).
    BtHeader,
    /// The n-th of the Bluetooth detail's devices (`Bt::devices`).
    BtDevice(usize),
    /// The "Nearby" heading over the devices found while the detail is open.
    BtNearby,
    /// "Bluetooth is off".
    BtNote(&'static str),
    /// The pairing code under its device.
    BtCode,
    /// The VPN detail's "‹ VPN".
    VpnHeader,
    /// The n-th of the VPN detail's profiles (`Vpn::listed`).
    VpnProfile(usize),
    /// "More…" (`[quick] vpn_more`).
    VpnMore,
    /// The Shield detail's "‹ Shield".
    ShieldHeader,
    /// The n-th of the Shield detail's blocked devices.
    ShieldDevice(usize),
    /// "Reading…", "No blocked device", "Cannot list the devices", "Shield is off".
    ShieldNote(&'static str),
    /// The do-not-disturb detail's "‹ Do not disturb".
    DndHeader,
    /// The n-th of the do-not-disturb detail's choices (`dnd::CHOICES`).
    DndChoice(usize),
    /// The battery detail's "‹ Battery".
    BatteryHeader,
    /// Its health line.
    BatteryHealth,
    /// Its limit thresholds line.
    BatteryLimit,
    /// Its one button, the only selectable line.
    BatteryButton,
}

/// The rows shown, top to bottom.
pub fn shown(live: &Live, q: &Quick) -> Vec<Row> {
    ROWS.iter().map(|s| s.row).filter(|r| present(*r, live, q)).collect()
}

/// The lines drawn: the rows with a separator between two blocks; in the detail, its header, a
/// separator and the sinks.
pub fn lines(live: &Live, q: &Quick) -> Vec<Line> {
    if q.bt.open {
        return q.bt.lines();
    }
    if q.vpn.open {
        return q.vpn.lines(live.config);
    }
    if q.dnd.open {
        return q.dnd.lines();
    }
    if q.battery.open {
        return q.battery.lines(live);
    }
    if q.shield.open {
        return q.shield.lines();
    }
    if q.wifi.open {
        return q.wifi.lines(live.config);
    }
    if q.detail {
        let mut v = vec![Line::Header, Line::Separator];
        v.extend((0..q.sinks.len()).map(Line::Sink));
        return v;
    }
    let mut v = Vec::new();
    let mut block = None;
    for r in shown(live, q) {
        if block.is_some_and(|b| b != r.group()) {
            v.push(Line::Separator);
        }
        block = Some(r.group());
        v.push(Line::Row(r));
    }
    v
}
