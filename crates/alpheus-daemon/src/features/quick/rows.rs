//! The quick panel's rows and lines: which rows exist (`Row`, the `ROWS` table), which show (`shown`),
//! and the lines drawn (`Line`, `lines`).
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use super::draw::{
    dnd_switch, draw_airplane, draw_bluetooth, draw_brightness, draw_headset, draw_kbd, draw_mark, draw_mic, draw_night, draw_profile,
    draw_shield, draw_volume, draw_vpn, draw_wifi, session_row, text_row, write_cell,
};
use super::{KEEP_AWAKE, Live, MIXER, Quick};
use crate::features::battery;
use crate::features::quick::bt::Bt;
use alpheus_bar::grid::{Grid, Style};
use alpheus_bar::segments::BELL;
use alpheus_bar::session;
use alpheus_config::config::{QuickConfig, ToggleConfig};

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

/// A configured toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    KeepAwake,
    NightLight,
}

impl Toggle {
    pub const ALL: [Toggle; 2] = [Toggle::KeepAwake, Toggle::NightLight];

    /// Its place in `Quick::toggles` and `Quick::reread_toggles`.
    pub fn index(self) -> usize {
        match self {
            Toggle::KeepAwake => 0,
            Toggle::NightLight => 1,
        }
    }

    pub fn config(self, c: &QuickConfig) -> &ToggleConfig {
        match self {
            Toggle::KeepAwake => &c.keep_awake,
            Toggle::NightLight => &c.night_light,
        }
    }

    /// In the log: "quick: keep awake".
    pub(super) fn word(self) -> &'static str {
        match self {
            Toggle::KeepAwake => "keep awake",
            Toggle::NightLight => "night light",
        }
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

/// One row of the panel's table.
pub(super) struct RowSpec {
    /// The variant this row is for; also its index (a test pins it).
    pub(super) row: Row,
    /// For the log line "quick shown (rows: …)".
    pub(super) name: &'static str,
    /// Its block: the sliders, the toggles, the session buttons (a 1 px line between two).
    pub(super) group: u8,
    /// Whether it shows: a row whose tool, hardware or command is missing does not.
    present: fn(&Live, &Quick) -> bool,
    /// Draws it, `selected` for the band.
    pub(super) draw: fn(&mut Grid, &Live, &Quick, bool),
}

/// Every row, top to bottom: also the order a selection falls back along when its row
/// goes. A test pins each entry's `row` to its index. Adding a row:
/// - a toggle with no configuration (like the microphone or do-not-disturb): a `Row` variant at its
///   place, one entry here (its `draw_*` in `draw.rs`, `draw_mark` for a switch), its Space/Enter arm
///   in `Quick::act`;
/// - a configured toggle (like keep awake): also a `Toggle` variant with its `index`, `config` and
///   `word` arms, its `QuickConfig` field in config.rs (default, argv and state checks, the bar.toml
///   header) and its state read in `app.rs`. The per-toggle arrays follow `Toggle::ALL`.
pub(super) const ROWS: [RowSpec; 17] = [
    RowSpec {
        row: Row::Volume,
        name: "volume",
        group: 0,
        present: |live, _| live.sound.is_some_and(|s| s.sink.is_some()),
        draw: draw_volume,
    },
    RowSpec { row: Row::Headset, name: "headset", group: 0, present: |_, q| q.headset.is_some(), draw: draw_headset },
    RowSpec { row: Row::Brightness, name: "brightness", group: 0, present: |_, q| q.backlight.is_some(), draw: draw_brightness },
    RowSpec { row: Row::KbdBacklight, name: "kbd-backlight", group: 0, present: |_, q| q.kbd.is_some(), draw: draw_kbd },
    RowSpec { row: Row::Airplane, name: "airplane", group: 1, present: |_, q| q.airplane.is_some(), draw: draw_airplane },
    RowSpec { row: Row::Wifi, name: "wifi", group: 1, present: |_, q| q.wifi.shows(), draw: draw_wifi },
    RowSpec { row: Row::Bluetooth, name: "bluetooth", group: 1, present: |live, _| Bt::shows(live.bluetooth), draw: draw_bluetooth },
    RowSpec { row: Row::Vpn, name: "vpn", group: 1, present: |_, q| q.vpn.shows(), draw: draw_vpn },
    RowSpec { row: Row::Shield, name: "shield", group: 1, present: |live, _| live.shield.is_some(), draw: draw_shield },
    RowSpec { row: Row::Mic, name: "mic", group: 1, present: |live, _| live.sound.is_some_and(|s| s.source.is_some()), draw: draw_mic },
    RowSpec {
        row: Row::Mixer,
        name: "mixer",
        group: 1,
        present: |live, _| super::more::mixer(live.config).shown(),
        draw: |g, _, _, selected| text_row(g, Some(MIXER), "Mixer…", "", Style::NORMAL, selected),
    },
    RowSpec {
        row: Row::Dnd,
        name: "dnd",
        group: 1,
        present: |live, _| live.dnd.is_some(),
        draw: |g, live, _, selected| {
            text_row(g, Some(BELL), "Do not disturb", "", Style::NORMAL, selected);
            let (text, style) = dnd_switch(live);
            write_cell(g, &text, style);
        },
    },
    RowSpec {
        row: Row::Profile,
        name: "profile",
        group: 1,
        present: |live, _| live.profile.is_some_and(|p| p.active.is_some() && !p.offered.is_empty()),
        draw: draw_profile,
    },
    RowSpec { row: Row::Battery, name: "battery", group: 1, present: |live, _| battery::row_shows(live), draw: battery::draw_row },
    RowSpec {
        row: Row::KeepAwake,
        name: "keep-awake",
        group: 1,
        present: |live, _| !live.config.keep_awake.toggle.is_empty(),
        draw: |g, _, q, selected| draw_mark(g, KEEP_AWAKE, "Keep awake", q.toggles[Toggle::KeepAwake.index()], selected),
    },
    RowSpec {
        row: Row::NightLight,
        name: "night-light",
        group: 1,
        present: |live, _| live.night.is_some() || !live.config.night_light.toggle.is_empty(),
        draw: draw_night,
    },
    RowSpec {
        row: Row::Session,
        name: "session",
        group: 2,
        present: |live, _| session::any_panel_button(live.config, live.session_builtins),
        draw: session_row,
    },
];

/// Whether `r` shows: a row whose tool, hardware or command is missing does not.
pub(super) fn present(r: Row, live: &Live, q: &Quick) -> bool {
    (r.spec().present)(live, q)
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
