//! The rows' table: one `RowSpec` per row of the panel, top to bottom, and whether a row shows.
//!
//! Never: what the panel's state never does (a command, a thread, a clock, a panic).

use crate::details::battery;
use crate::details::bt::Bt;
use crate::layout::draw::{
    dnd_switch, draw_airplane, draw_bluetooth, draw_brightness, draw_headset, draw_kbd, draw_mark, draw_mic, draw_night, draw_profile,
    draw_shield, draw_volume, draw_vpn, draw_wifi, session_row, text_row, write_cell,
};
use crate::layout::row::Row;
use crate::panel::live::Live;
use crate::panel::quick::{KEEP_AWAKE, MIXER, Quick};
use alpheus_bar::launch::session;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::segments::glyphs::BELL;
use alpheus_config::panels::toggle::Toggle;

/// One row of the panel's table.
pub(crate) struct RowSpec {
    /// The variant this row is for; also its index (a test pins it).
    pub(crate) row: Row,
    /// For the log line "quick shown (rows: …)".
    pub(crate) name: &'static str,
    /// Its block: the sliders, the toggles, the session buttons (a 1 px line between two).
    pub(crate) group: u8,
    /// Whether it shows: a row whose tool, hardware or command is missing does not.
    present: fn(&Live, &Quick) -> bool,
    /// Draws it, `selected` for the band.
    pub(crate) draw: fn(&mut Grid, &Live, &Quick, bool),
}

/// Every row, top to bottom: also the order a selection falls back along when its row
/// goes. A test pins each entry's `row` to its index. Adding a row:
/// - a toggle with no configuration (like the microphone or do-not-disturb): a `Row` variant at its
///   place, one entry here (its `draw_*` in `draw.rs`, `draw_mark` for a switch), its Space/Enter arm
///   in `Quick::act`;
/// - a configured toggle (like keep awake): also a `Toggle` variant with its `index`, `config` and
///   `word` arms, its `QuickConfig` field in config.rs (default, argv and state checks, the bar.toml
///   header) and its state read in `app.rs`. The per-toggle arrays follow `Toggle::ALL`.
pub(crate) const ROWS: [RowSpec; 17] = [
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
        present: |live, _| crate::panel::more::mixer(live.config).shown(),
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
    RowSpec { row: Row::Battery, name: "battery", group: 1, present: |live, _| battery::shows(live), draw: battery::draw_row },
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
pub(crate) fn present(r: Row, live: &Live, q: &Quick) -> bool {
    (r.spec().present)(live, q)
}
