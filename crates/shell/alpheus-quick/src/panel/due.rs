//! `Due`, what a tick of the panel finds due: re-reads, a repaint, commands that waited.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use crate::details::bt::order::BtOrder;
use crate::panel::quick_action::QuickAction;
use alpheus_config::panels::toggle::Toggle;

/// went, a slider back on the level read), and the slider levels that waited for their window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Due {
    pub backlight: bool,
    /// The keyboard backlight's re-read.
    pub kbd: bool,
    /// The radios' re-read (airplane mode), after a radio command.
    pub airplane: bool,
    pub toggles: [bool; Toggle::ALL.len()],
    pub redraw: bool,
    /// Commands to spawn; a session countdown that ended is a `RunAndClose` (the wiring closes the panel after it).
    pub run: Vec<QuickAction>,
    /// A Wi-Fi connection failed at this tick (the 20 s timeout): why, for the log.
    pub wifi_failed: Option<&'static str>,
    /// Bluetooth's log lines at this tick (an action's timeout), and its orders (a pairing
    /// cancelled, a call forgotten).
    pub bt_logs: Vec<String>,
    pub bt_orders: Vec<BtOrder>,
    /// A VPN connection failed at this tick (the 20 s timeout): why, for the log.
    pub vpn_failed: Option<&'static str>,
    /// The Shield row's `failed` ended at this tick: the wiring clears the model's and republishes.
    pub shield_failed: bool,
}
