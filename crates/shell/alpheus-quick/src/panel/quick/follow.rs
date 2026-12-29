//! The quick panel following what the rest of the daemon learns.
//!
//! That is the details opening, and the states, scopes and answers the wiring hands the panel.
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use super::*;

/// Re-reads after a command: the backlight (and the keyboard's), a configured toggle's state (and
/// the radios' after a radio command).
pub const BRIGHTNESS_REREAD: Duration = Duration::from_millis(150);
pub const TOGGLE_REREAD: Duration = Duration::from_millis(300);
/// A slider sends at most one command per window this long: a held key, the wheel or clicks in a
/// row coalesce into the latest level, sent when the window ends. See docs/decisions.md, "A slider
/// sends one level per 150 ms window and keeps showing it". The window is the length of the
/// backlight's re-read delay.
pub const COALESCE: Duration = BRIGHTNESS_REREAD;
/// How long a slider keeps showing (and stepping from) the level it sent while the live source
/// (pw-dump, sysfs) still reports another one: wpctl or brightnessctl may take longer than a window
/// to apply it.
pub const SETTLE: Duration = Duration::from_secs(1);

/// What a Wi-Fi state brought (`Quick::set_wifi`): the action to take (a rescan, a cleanup), and why
/// a connection failed, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNews {
    action: QuickAction,
    failed: Option<&'static str>,
}

impl WifiNews {
    /// The action to take, once the failure is read.
    pub fn into_action(self) -> QuickAction {
        self.action
    }

    /// Why the attempt failed, for the log.
    pub fn failed(&self) -> Option<&'static str> {
        self.failed
    }
}

impl Quick {
    /// `›`, or Enter on the volume: the outputs in place of the rows, the default chosen.
    /// With a single sink, nothing.
    pub(super) fn open_outputs(&mut self) -> QuickAction {
        if self.sinks.len() < 2 {
            return QuickAction::Nothing;
        }
        self.detail = true;
        self.sink = default_sink(&self.sinks);
        self.top = 0;
        QuickAction::Redraw
    }

    /// Enter, →, or a click on the Wi-Fi row: its detail in place of the rows.
    pub(super) fn open_wifi(&mut self) -> QuickAction {
        if !self.wifi.shows() {
            return QuickAction::Nothing;
        }
        self.detail = false;
        self.top = 0;
        self.wifi.open_detail()
    }

    /// The D-Bus thread's Wi-Fi state, while open (`app.rs`, `quick_take`). The detail opened before
    /// the state (the network module, `--quick wifi`): the first state rescans for it, or, with no
    /// device, lets it go (`follow_wifi` then picks the first row). The selection is never touched.
    pub fn set_wifi(&mut self, state: Option<WifiState>, now: Instant) -> WifiNews {
        let (action, failed) = self.wifi.set_state(state, now);
        WifiNews { action: self.spend_wifi_wait().unwrap_or(action), failed }
    }

    /// The wait of a detail opened before the state, spent on the first state read: its opening
    /// reads (the rescan) when there is a device to read. None: nothing was waited for.
    fn spend_wifi_wait(&mut self) -> Option<QuickAction> {
        // `std::mem::take` reads the flag and leaves `false` behind in one step: spent at most once.
        if !std::mem::take(&mut self.wifi.awaiting) {
            return None;
        }
        self.wifi.shows().then(|| self.wifi.rescan_and_check())
    }

    /// A followed attempt was just taken back with the state it saw (`app.rs`, `resumed`): the
    /// wait of the detail opened at once spent on that state, since none is coming. None: nothing
    /// to read.
    pub fn resumed_wifi_focus(&mut self) -> Option<QuickAction> {
        self.wifi.state.as_ref()?;
        self.spend_wifi_wait()
    }

    /// The D-Bus thread's Wi-Fi state for the open panel (`app.rs`, `quick_take`): `set_wifi`, then
    /// fitted. The window follows the selection only when the state moved it (a reorder, the detail opened),
    /// never undoing a wheel scroll on a mere strength change.
    pub fn follow_wifi(&mut self, live: &Live, state: Option<WifiState>, now: Instant) -> WifiNews {
        let waited = self.wifi.awaiting;
        let news = self.set_wifi(state, now);
        self.follow_selection(live);
        if waited && !self.wifi.shows() {
            self.first_row(live);
        }
        news
    }

    /// The selection on the first row shown, from the top: a detail asked for at open that has no row.
    fn first_row(&mut self, live: &Live) {
        if let Some(r) = shown(live, self).first() {
            self.back_on(*r);
        }
    }

    /// Fitted after a list's new state; the window moves only when the selected line did.
    fn follow_selection(&mut self, live: &Live) {
        self.fit(live);
        let all = lines(live, self);
        let at = self.selected_line(&all);
        if at != self.kept_at {
            self.keep_visible(at, all.len());
        }
    }

    /// What the D-Bus thread is to read while the panel is open.
    pub fn wifi_scope(&self) -> WifiScope {
        self.wifi.scope()
    }

    /// Enter, →, or a click on the Bluetooth row: its detail in place of
    /// the rows, discovery started on a powered adapter.
    pub(super) fn open_bt(&mut self, live: &Live) -> QuickAction {
        if !present(Row::Bluetooth, live, self) {
            return QuickAction::Nothing;
        }
        self.detail = false;
        self.wifi.close_detail();
        self.top = 0;
        self.bt.open_detail()
    }

    /// Enter, →, or a click on the VPN row: its detail in place of the rows.
    pub(in crate::panel) fn open_vpn(&mut self, live: &Live) -> QuickAction {
        if !present(Row::Vpn, live, self) {
            return QuickAction::Nothing;
        }
        self.detail = false;
        self.wifi.close_detail();
        self.top = 0;
        self.vpn.open_detail()
    }

    /// The D-Bus thread's VPN state, while open (`app.rs`, `quick_take`). The detail opened before the state
    /// (`--quick vpn`) waits for it: the first state read spends it. Returns why a connection failed,
    /// for the log (`WifiNews`' shape, no action: nothing is cleaned up).
    pub fn set_vpn(&mut self, state: Option<VpnState>, now: Instant) -> WifiNews {
        // The detail opened before the state waits for it: spent on the first one read.
        self.vpn.awaiting = false;
        let failed = self.vpn.set_state(state, now);
        WifiNews { action: QuickAction::Redraw, failed }
    }

    /// `set_vpn`, then fitted; the window follows the selection only when the state moved it (as
    /// `follow_wifi`).
    pub fn follow_vpn(&mut self, live: &Live, state: Option<VpnState>, now: Instant) -> WifiNews {
        let waited = self.vpn.awaiting;
        let news = self.set_vpn(state, now);
        self.follow_selection(live);
        if waited && !self.vpn.shows() {
            self.first_row(live);
        }
        news
    }

    /// What the D-Bus thread is to read for the VPNs while the panel is open.
    pub fn vpn_scope(&self) -> VpnScope {
        self.vpn.scope()
    }

    /// Enter, →, or a press on the switch of the do-not-disturb row: its detail in place of the rows.
    pub(super) fn open_dnd(&mut self, live: &Live) -> QuickAction {
        if !present(Row::Dnd, live, self) {
            return QuickAction::Nothing;
        }
        self.detail = false;
        self.top = 0;
        self.dnd.open(live);
        QuickAction::Redraw
    }

    /// Enter, →, or a click on the Battery row: its detail in place of the rows.
    pub(super) fn open_battery(&mut self, live: &Live) -> QuickAction {
        if !present(Row::Battery, live, self) {
            return QuickAction::Nothing;
        }
        self.detail = false;
        self.top = 0;
        self.battery.open();
        QuickAction::Redraw
    }

    /// Enter, →, or a click on the Shield row: its detail in place of the rows, a
    /// read of the blocked devices asked for while the mode is on. Nothing when `blocked` is `[]`.
    pub fn open_shield(&mut self, live: &Live) -> QuickAction {
        let (Some(view), true) = (live.shield, present(Row::Shield, live, self)) else { return QuickAction::Nothing };
        self.detail = false;
        self.wifi.close_detail();
        self.vpn.close_detail();
        self.dnd.open = false;
        self.battery.open = false;
        self.top = 0;
        self.shield.open_detail(&view)
    }

    /// A detail the Shield's cannot replace in place is open: the Bluetooth one carries orders for the
    /// acting connection and the Wi-Fi one a password field, so the wiring closes the whole panel through
    /// its proper path before opening the Shield's (the VPN, do-not-disturb and battery details close in place).
    pub fn other_detail_open(&self) -> bool {
        self.bt.open || self.wifi.open
    }

    /// The acting connection's answer to `call` (`Bt::answered`), then fitted; the log line, if any.
    pub fn bt_answered(&mut self, call: &ActCall, result: Result<(), ActError>, now: Instant) -> (QuickAction, Option<String>) {
        let r = self.bt.answered(call, result, now);
        self.bt.fit();
        r
    }

    /// One of BlueZ's agent requests (`Bt::agent`), then fitted; a code question cancels a pending
    /// `Forget?`.
    pub fn bt_agent(&mut self, id: AgentId, request: AgentRequest, now: Instant) -> QuickAction {
        let a = self.bt.agent(id, request, now);
        if matches!(self.bt.code, Some(Code::Question { .. })) && matches!(self.confirm, Some((Question::Forget(_), _))) {
            self.confirm = None;
        }
        self.bt.fit();
        a
    }

    /// The panel closing: a pending `Forget?` dropped, then `Bt::leaving`'s orders.
    pub fn bt_leaving(&mut self) -> Vec<BtOrder> {
        if matches!(self.confirm, Some((Question::Forget(_), _))) {
            self.confirm = None;
        }
        self.bt.leaving()
    }

    /// The D-Bus thread's Bluetooth view for the open panel (`Bt::set_view`), then fitted: the
    /// selection back on the row when the detail closed under it; the window follows the selection
    /// only when it moved (as `follow_wifi`).
    pub fn follow_bt(&mut self, live: &Live, view: Option<BtView>, now: Instant) -> QuickAction {
        let was_open = self.bt.open;
        let action = self.bt.set_view(view, now);
        if was_open && !self.bt.open {
            self.back_on(Row::Bluetooth);
        }
        self.follow_selection(live);
        action
    }
}
