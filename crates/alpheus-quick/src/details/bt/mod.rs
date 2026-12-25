//! The quick panel's Bluetooth: the row, the devices behind it and the pairing codes.
//!
//! This is the pure half; the wiring is `bt_app.rs`.
//!
//! Never: write a file, run a command, start a thread, arm a timer, read a clock, call BlueZ itself,
//!   put a device in a log line, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A pairing is answered by alpheus's own
//!   agent, for that device only")

use crate::details::wifi::VALUE_CELLS;
use crate::layout::line::Line;
use crate::panel::question::Question;
use crate::panel::quick::{moved, nav};
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::segments::glyphs::{BLUETOOTH, BLUETOOTH_CONNECTED};
use alpheus_base::text;
use alpheus_common::backends::bluetooth::rules::paired_key;
use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::agent_reply::AgentReply;
use alpheus_sources::bluetooth::bt_adapter::BtAdapter;
use alpheus_sources::bluetooth::bt_entry::BtEntry;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::quick::failed_shown::FAILED_SHOWN;
use std::time::{Duration, Instant};

use action::Action;
use code::Code;
use order::BtOrder;
use step::Step;

pub mod action;
mod calls;
pub mod code;
mod detail;
mod input;
pub mod order;
mod pairing;
mod rows;
pub mod step;
mod timing;

/// The most devices the detail lists, paired and nearby together.
pub const ROWS_MAX: usize = 32;
/// The row's glyph for an adapter that is off or blocked: `md-bluetooth-off` (Nerd Font's Material
/// Design set; the bar's module has no glyph for off, it hides). The on and connected glyphs are the
/// module's own (`glyphs::BLUETOOTH`, `glyphs::BLUETOOTH_CONNECTED`), so the row draws as the
/// module does.
pub const BT_OFF: char = '\u{f00b2}';
/// A device's glyph by its kind: headphones, keyboard, mouse, speaker, cellphone, and the
/// bluetooth-connect glyph for any other kind.
pub const HEADSET: char = '\u{f02cb}';
pub const KEYBOARD: char = '\u{f030c}';
pub const MOUSE: char = '\u{f037d}';
pub const SPEAKER: char = '\u{f04c3}';
pub const PHONE: char = '\u{f03f2}';
pub const GENERIC: char = BLUETOOTH_CONNECTED;
/// The note the detail shows with the adapter off, and the heading above the nearby devices.
pub const OFF_NOTE: &str = "Bluetooth is off";
pub const NEARBY: &str = "Nearby";
/// A paired, unconnected device's tag.
const PAIRED_TAG: &str = "paired";
/// The tag a device shows while its forget question is asked.
const FORGET_TAG: &str = "Forget? ⏎";
/// How long each call of an action may wait for its answer: an action with several calls
/// (a pairing is a pair, a trust, a connect) gives each one its own.
pub const CALL_DEADLINE: Duration = Duration::from_secs(30);
/// BlueZ's answer for an object that went (a device removed meanwhile): the action ends silently.
const UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";

/// The panel's Bluetooth state: dropped whole with the panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bt {
    /// What the D-Bus thread last read; None: nothing yet, or BlueZ gone.
    pub view: Option<BtView>,
    /// The detail shows in place of the rows.
    pub open: bool,
    /// The selected device by object path (never by index, so a row inserted above does not move the
    /// selection); None: the header.
    pub selected: Option<String>,
    /// Discovery was asked for during this open, and the adapter has stayed powered since (a
    /// powered-off adapter ends it on BlueZ's side).
    pub discovering: bool,
    /// `rfkill unblock bluetooth` ran: the adapter is powered on once BlueZ reports it unblocked.
    pub power_after_unblock: bool,
    /// The one action running.
    pub action: Option<Action>,
    /// The device whose action failed, and until when its tag reads `failed`.
    pub failed: Option<(String, Instant)>,
    /// The code of the running pairing.
    pub code: Option<Code>,
}

/// The call that sets the adapter's power to `on`.
fn powered(a: &BtAdapter, on: bool) -> ActCall {
    ActCall::Powered { adapter: a.path.clone(), on }
}

/// The orders as an action for the wiring: a redraw when there are none.
fn orders(v: Vec<BtOrder>) -> QuickAction {
    if v.is_empty() { QuickAction::Redraw } else { QuickAction::Bluetooth(v) }
}

impl Bt {
    /// Whether the row shows: BlueZ has an adapter. `Absent`, or a state the bar has not read, hides
    /// it.
    pub fn shows(bt: Option<&BtState>) -> bool {
        matches!(bt, Some(BtState::Off | BtState::On { .. }))
    }

    /// The view's adapter, if a view was read and BlueZ has one.
    fn adapter(&self) -> Option<&BtAdapter> {
        // `?` after an Option that is None ends the function with None.
        self.view.as_ref()?.adapter.as_ref()
    }

    /// Whether the view's adapter is powered on (false without a view or an adapter).
    fn powered(&self) -> bool {
        match self.adapter() {
            Some(a) => a.powered,
            None => false,
        }
    }

    /// The row's glyph: the connected one when a device is connected, the module's own on glyph for
    /// an adapter that is on, else the off glyph.
    pub fn glyph(&self, bt: &BtState) -> char {
        match bt {
            BtState::On { devices } if !devices.is_empty() => BLUETOOTH_CONNECTED,
            BtState::On { .. } => BLUETOOTH,
            _ => BT_OFF,
        }
    }

    /// The row's value: the first connected device's name (the bar's order, cleaned, cut
    /// to `VALUE_CELLS`, `?` when nothing is left), else `on`, `off`, or `blocked` when rfkill holds
    /// the adapter off.
    pub fn value(&self, bt: &BtState) -> String {
        if let BtState::On { devices } = bt {
            match devices.first() {
                Some(d) => {
                    let name = text::clean(&d.name);
                    if name.trim().is_empty() { "?".into() } else { truncate(&name, VALUE_CELLS) }
                }
                None => "on".into(),
            }
        } else {
            let blocked = match self.adapter() {
                Some(a) => a.blocked,
                None => false,
            };
            if blocked { "blocked".into() } else { "off".into() }
        }
    }

    /// The detail's devices: none unless the adapter is powered; the paired ones,
    /// connected first, then by name (any case), then the ones nearby in the reader's order; at most
    /// `ROWS_MAX` in all.
    pub fn devices(&self) -> Vec<&BtEntry> {
        if !self.powered() {
            return Vec::new();
        }
        let Some(v) = self.view.as_ref() else { return Vec::new() };
        let mut paired: Vec<&BtEntry> = v.paired.iter().collect();
        // The key is computed once per device; the path breaks a tie between two equal names.
        paired.sort_by_cached_key(|e| (paired_key(e.connected, &e.label), e.path.clone()));
        paired.into_iter().chain(&v.nearby).take(ROWS_MAX).collect()
    }

    /// The action and its code end: a pending code question rejected; its call forgotten when its
    /// answer is still awaited (`forget` true); `failed` on its device until `FAILED_SHOWN` after
    /// `failed_at`, if given. The orders to send are returned.
    fn finish(&mut self, forget: bool, failed_at: Option<Instant>) -> Vec<BtOrder> {
        let mut v = self.end_code();
        if let Some(a) = self.action.take() {
            if let (Some(at), Some(d)) = (failed_at, a.device) {
                self.failed = Some((d, at + FAILED_SHOWN));
            }
            if forget {
                v.push(BtOrder::Forget(a.call));
            }
        }
        v
    }

    /// The code goes; a pending code question is rejected (the order to send is returned).
    fn end_code(&mut self) -> Vec<BtOrder> {
        match self.code.take() {
            Some(Code::Question { id, .. }) => vec![BtOrder::Reply(id, AgentReply::Rejected)],
            _ => Vec::new(),
        }
    }

    /// Starts an action on `call`, its deadline `CALL_DEADLINE` after `now` (None: no deadline yet,
    /// `arm` gives one); returns the order that sends the call.
    fn start(&mut self, device: Option<String>, step: Step, call: ActCall, now: Option<Instant>) -> BtOrder {
        self.action = Some(Action { device, step, call: call.clone(), deadline: now.map(|n| n + CALL_DEADLINE) });
        BtOrder::Call(call)
    }
}
