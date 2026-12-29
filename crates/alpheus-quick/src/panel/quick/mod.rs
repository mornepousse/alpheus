//! The quick settings panel's model: its rows, what input does to them, and the commands it asks for.
//!
//! Input is a key, a click or the wheel.
//!
//! Never: write a file, make a raw system call, run a command, start a thread, arm a timer, read a
//!   clock (the wiring passes `now`), log a command's argv, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A slider sends one level per 150 ms window
//!   and keeps showing it")

use crate::details::battery::BatteryDetail;
use crate::details::bt::Bt;
use crate::details::bt::code::Code;
use crate::details::bt::order::BtOrder;
use crate::details::dnd::DndDetail;
use crate::details::shield::ShieldPanel;
use crate::details::vpn::Vpn;
use crate::details::wifi::Wifi;
use crate::layout::draw::{dnd_switch, session_cells};
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::layout::table::present;
use crate::panel::backlight::Backlight;
use crate::panel::focus::Focus;
use crate::panel::live::Live;
use crate::panel::more;
use crate::panel::question::Question;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::launch::confirm::{self, ConfirmStep};
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::widgets::level::PERCENT_CELLS;
use alpheus_bar::widgets::list;
pub use alpheus_bar::{
    launch::{
        confirm::{CONFIRM, CONFIRM_AFTER},
        session::{LOCK, LOGOUT, REBOOT, Session},
    },
    layout::icons::POWER,
};
use alpheus_common::radios::kbd_backlight::{self, Kbd};
use alpheus_common::radios::rfkill::airplane::Airplane;
use alpheus_config::panels::toggle::Toggle;
use alpheus_sources::backlight::BRIGHTNESS_MIN;
use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::act_error::ActError;
use alpheus_sources::bluetooth::act::agent_id::AgentId;
use alpheus_sources::bluetooth::act::agent_request::AgentRequest;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::sink::Sink;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::quick::night_row::NightRow;
use alpheus_vocab::quick::source::SOURCE;
use alpheus_vocab::shield::shield_ask::ShieldAsk;
use std::time::{Duration, Instant};

use commands::{airplane_command, bar_value, brightness_command, cycle, default_sink, kbd_command, switches_a_radio, volume_command};
use follow::TOGGLE_REREAD;
use pace::Pace;

mod commands;
mod due;
pub mod follow;
pub(crate) mod keys;
pub mod pace;
mod pointer;
mod setters;
mod view;

/// Content width in cells; a row is two more (a blank pad cell each side, as the other popups').
pub const WIDTH: u16 = 32;
/// A slider's glyph (Boxed coordinates: column 0 is the pad), where `osd::level` starts.
pub const GLYPH_AT: u16 = 1;
/// A slider's bar: its first column (after the glyph and a space) and its cells.
pub const BAR_START: u16 = GLYPH_AT + 2;
pub const BAR: u16 = 22;
/// The percentage's first cell ("{:>3}%", `osd::PERCENT_CELLS`).
pub const PERCENT_AT: u16 = 26;
// `osd::level(g, GLYPH_AT, PERCENT_AT + PERCENT_CELLS, …)` draws `end − at − 3 − PERCENT_CELLS`
// bar cells: the click mapping (`bar_value`) counts on BAR being that width. The `const _` line
// is checked when the program is built, so changing one number without the others does not compile.
const _: () = assert!(PERCENT_AT + PERCENT_CELLS - GLYPH_AT - 3 - PERCENT_CELLS == BAR);
/// The volume's `›` (the outputs detail), on the column where the text rows end.
pub const MORE_AT: u16 = 32;
/// wpctl's targets: the default output, as the bar's own clicks name it, and the default input.
pub const SINK: &str = alpheus_bar::input::actions::SINK;
// The row glyphs: Nerd Font Material Design icons; the session row's are
// session.rs's (shared with the power menu).
pub const KEEP_AWAKE: char = '\u{f0176}';
pub const NIGHT_LIGHT: char = '\u{f0594}';
pub const MIXER: char = '\u{f066a}'; // md-tune_vertical
pub const KBD_BACKLIGHT: char = '\u{f030c}'; // md-keyboard
pub const AIRPLANE: char = '\u{f001d}'; // md-airplane
/// The tag a list's entry shows while what was asked of it runs.
pub(crate) const RUNNING_TAG: &str = "…";
/// The tag a list's entry shows for `FAILED_SHOWN` after what ran on it failed.
pub(crate) const FAILED_TAG: &str = "failed";

/// A slider's move: by a step, or to a level.
#[derive(Debug, Clone, Copy)]
enum Level {
    Up(u8),
    Down(u8),
    Set(u8),
}

impl Level {
    /// From `from`, clamped to `min..=100`.
    fn from(self, from: u8, min: u8) -> u8 {
        match self {
            Level::Up(s) => from.saturating_add(s),
            Level::Down(s) => from.saturating_sub(s),
            Level::Set(n) => n,
        }
        .clamp(min, 100)
    }
}

/// The open panel's own state: dropped whole with its popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quick {
    /// The selected row, by identity: a row appearing or going above it never moves it.
    pub selected: Row,
    /// The session button chosen on its row.
    pub button: Session,
    /// The outputs detail shows in place of the rows.
    pub detail: bool,
    /// The sink chosen in the detail, by node id.
    pub sink: Option<u32>,
    pub sinks: Vec<Sink>,
    /// The default sink's headset, while the panel is open (`set_headset`).
    pub headset: Option<Headset>,
    pub backlight: Option<Backlight>,
    /// The keyboard backlight, while the panel is open (`set_kbd`); None hides its row.
    pub kbd: Option<Kbd>,
    /// Airplane mode, while the panel is open (`set_airplane`); None hides its row.
    pub airplane: Option<Airplane>,
    /// When to read the radios again: TOGGLE_REREAD after a radio command.
    pub reread_airplane: Option<Instant>,
    /// Keep awake, night light: on, off, or unknown (`·`).
    pub toggles: [Option<bool>; Toggle::ALL.len()],
    /// "Reboot? ⏎" (or "Power off? ⏎") until that instant.
    pub confirm: Option<(Question, Instant)>,
    /// Reboot or Power off confirmed with `[power] countdown` set: the session row counts down.
    pub ticking: Option<keys::Counting>,
    /// The volume shown and sent while its slider moves, and the default sink's node it
    /// was set for; None: pw-dump's own level. Kept until pw-dump reports it, or SETTLE passes.
    pub volume_level: Option<u8>,
    pub volume_sink: Option<String>,
    /// The sliders' paces; the backlight is re-read once its window ends with nothing waiting.
    pub volume: Pace,
    pub brightness: Pace,
    pub kbd_pace: Pace,
    /// After a quiet window, until when the level sent stands against a live one that differs.
    pub volume_settle: Option<Instant>,
    pub brightness_settle: Option<Instant>,
    pub kbd_settle: Option<Instant>,
    /// When to re-read each toggle's state.
    pub reread_toggles: [Option<Instant>; Toggle::ALL.len()],
    /// The first line shown, and the rows the panel may take under its bar.
    pub top: usize,
    pub room: u16,
    /// The selected line's index when the window last followed it: a Wi-Fi state that leaves it
    /// there leaves the window (a wheel scroll) alone.
    pub kept_at: Option<usize>,
    /// Programs that failed to start during this open: each logged once.
    pub failed: Vec<String>,
    /// The Wi-Fi row and its detail (`wifi.rs`).
    pub wifi: Wifi,
    /// The Bluetooth row and its detail (`bt.rs`).
    pub bt: Bt,
    /// The VPN row and its detail (`vpn.rs`).
    pub vpn: Vpn,
    /// The do-not-disturb detail (`dnd.rs`).
    pub dnd: DndDetail,
    /// The battery detail (`features/battery/panel/mod.rs`).
    pub battery: BatteryDetail,
    /// The Shield detail (`shield.rs`).
    pub shield: ShieldPanel,
}

/// ↑ ↓ Home End (and Ctrl+P, Ctrl+N) over a list of `len` entries, never wrapping: where they go
/// from `at` (nothing selected yet: to the first). None: another key.
pub(crate) fn nav(k: Key, at: Option<usize>, len: usize) -> Option<usize> {
    let last = len.saturating_sub(1);
    match k {
        Key::Up | Key::CtrlP => Some(at.map_or(0, |a| a.saturating_sub(1))),
        Key::Down | Key::CtrlN => Some(at.map_or(0, |a| (a + 1).min(last))),
        Key::Home => Some(0),
        Key::End => Some(last),
        _ => None,
    }
}

/// A selection put on `to`: Redraw when it moved.
pub(crate) fn moved<T: PartialEq>(selected: &mut T, to: T) -> QuickAction {
    if *selected == to {
        return QuickAction::Nothing;
    }
    *selected = to;
    QuickAction::Redraw
}

pub fn run(parts: &[&str], what: &str) -> QuickAction {
    QuickAction::Run { argv: argv(parts), what: what.to_string() }
}

pub fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

impl Quick {
    /// At open: the row `focus` asks for, else the first one shown.
    pub fn new(
        focus: Focus,
        live: &Live,
        sinks: Vec<Sink>,
        backlight: Option<Backlight>,
        toggles: [Option<bool>; Toggle::ALL.len()],
        room: u16,
    ) -> Quick {
        let mut q = Quick {
            selected: Row::Volume,
            button: Session::Lock,
            detail: false,
            sink: None,
            sinks,
            headset: None,
            backlight,
            kbd: None,
            airplane: None,
            reread_airplane: None,
            toggles,
            confirm: None,
            ticking: None,
            volume_level: None,
            volume_sink: None,
            volume: Pace::default(),
            brightness: Pace::default(),
            kbd_pace: Pace::default(),
            volume_settle: None,
            brightness_settle: None,
            kbd_settle: None,
            reread_toggles: [None; Toggle::ALL.len()],
            top: 0,
            kept_at: None,
            room,
            failed: Vec::new(),
            wifi: Wifi::default(),
            bt: Bt::default(),
            vpn: Vpn::default(),
            dnd: DndDetail::default(),
            battery: BatteryDetail::default(),
            shield: ShieldPanel::default(),
        };
        q.focus_on(focus, live);
        q.fit(live);
        q
    }

    /// Before each use: the detail closed when fewer than two sinks are left, its sink found again
    /// by id (else the default); the selection back on a shown row (the next one down the order when
    /// its own went, else the one above); the session button on a drawn one.
    pub fn fit(&mut self, live: &Live) {
        if self.bt.open && !present(Row::Bluetooth, live, self) {
            // The row went (BlueZ or its adapter gone): back on the rows, its orders dropped (the
            // acting connection goes with BlueZ).
            let _dropped = self.bt.close_detail();
            self.back_on(Row::Bluetooth);
        }
        self.bt.fit();
        if self.vpn.open && !self.vpn.awaiting && !present(Row::Vpn, live, self) {
            // The row went (the last profile, or NetworkManager): back on the rows.
            self.vpn.close_detail();
            self.back_on(Row::Vpn);
        }
        self.vpn.fit(live.config);
        if self.dnd.open && !present(Row::Dnd, live, self) {
            // The row went (the notifications module is not read): back on the rows.
            self.dnd.open = false;
            self.back_on(Row::Dnd);
        }
        if self.battery.open && !present(Row::Battery, live, self) {
            // The row went (UPower is gone, or the battery cannot be limited any more): back on the rows.
            self.battery.open = false;
            self.back_on(Row::Battery);
        }
        if self.shield.open && !present(Row::Shield, live, self) {
            // The row went (`[shield]` is gone): back on the rows.
            self.shield.close_detail();
            self.back_on(Row::Shield);
        }
        self.shield.fit(live.shield.as_ref());
        let was_open = self.wifi.open;
        self.wifi.fit(live.config, live.portal);
        if self.wifi.open {
            self.detail = false;
        } else if was_open {
            // The Wi-Fi detail closed under it (its device gone): back on the rows, from the top.
            self.back_on(Row::Wifi);
        }
        self.fit_volume(live);
        if self.detail && self.sinks.len() < 2 {
            self.detail = false;
            self.top = 0;
        }
        if self.detail && !self.sinks.iter().any(|s| Some(s.id) == self.sink) {
            self.sink = default_sink(&self.sinks);
        }
        // A reload that hides the session row takes its countdown with it.
        if self.ticking.is_some() && !present(Row::Session, live, self) {
            self.ticking = None;
        }
        self.fit_selection(live);
    }

    /// The earliest slider window's end, pending re-read or the question's end; None: nothing to
    /// wait for (no timer).
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.volume.until,
            self.brightness.until,
            self.kbd_pace.until,
            self.volume_settle,
            self.brightness_settle,
            self.kbd_settle,
            self.reread_airplane,
            self.confirm.as_ref().map(|(_, at)| *at),
            self.ticking.as_ref().map(keys::Counting::next),
            self.wifi.deadline(),
            self.bt.deadline(),
            self.vpn.deadline(),
            self.shield.deadline(),
        ]
        .into_iter()
        // The per-toggle deadlines join the same sequence; `flatten` drops the `None`s, so `min`
        // is the earliest one set, or `None` when nothing waits.
        .chain(self.reread_toggles)
        .flatten()
        .min()
    }
}

/// For the log line "quick shown (…)": the rows by name, and the sinks counted.
pub fn describe(live: &Live, q: &Quick) -> String {
    let names: Vec<&str> = shown(live, q).into_iter().map(Row::name).collect();
    format!("rows: {}; sinks: {}", names.join(" "), q.sinks.len())
}
