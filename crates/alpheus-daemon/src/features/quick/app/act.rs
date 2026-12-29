//! The open quick panel at work: keys, the pointer and the actions carried out.
//!
//! It also has the refresh, the timer's tick, and what the close lets go of.

use super::out::Out;
use super::wifi_follow::{WifiFollow, followed, run_each, wifi_closed};
use super::{airplane_at_open, panel_live, toggle_state};
use crate::features::notify::verb as notify_verb;
use crate::features::quick::spawn::{How, checked_line, quick_spawn_secret, start};
use crate::features::quick::wifi::outcome::Outcome;
use crate::features::quick::{self};
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::App;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_base::log::write as log;
use alpheus_common::dnd::choices::dnd_request;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::radios::kbd_backlight::{self, reread::KbdReread};
use alpheus_config::panels::toggle::Toggle;
use alpheus_popups::power::{PowerAction, PowerEntry, countdown_log};
use alpheus_quick::details::dnd::dnd_word;
use alpheus_quick::panel::live::Live;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_sources::backlight::{self, Reread};
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::popup::popup_kind::PopupKind;
use std::time::Instant;

impl App {
    /// ↑ ↓ ← →, Space, Enter, Escape, Home, End; the repeat tells a held key.
    pub(crate) fn quick_key(&mut self, k: Key) -> Out {
        let (repeat, now) = (self.popup.keyboard().repeat(), Instant::now());
        let action = self.quick_with(|q, live| q.key(live, k, repeat, now));
        self.quick_action(action)
    }

    /// A press acts on its row; the wheel steps a slider or moves the window.
    pub(crate) fn quick_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) -> Out {
        let now = Instant::now();
        let action = match (kind, cell) {
            (PopupPointer::Press(b), Some(c)) => self.quick_with(|q, live| q.press(live, c, b, now)),
            (PopupPointer::Motion, Some(c)) => self.quick_with(|q, live| q.hover(live, c)),
            (PopupPointer::Scroll(steps), _) => self.quick_with(|q, live| q.scroll(live, cell, steps, now)),
            _ => QuickAction::Nothing,
        };
        self.quick_action(action)
    }

    /// `f` on the open panel and what it reads; Nothing when the panel is not open.
    pub(crate) fn quick_with(&mut self, f: impl FnOnce(&mut Quick, &Live) -> QuickAction) -> QuickAction {
        // Taking these fields out of `self` at once lets the borrow checker see that the popup (changed
        // by `f`) and the bar and do-not-disturb state (only read to build `live`) are different things.
        let App { popup, bar, dnd, auto, .. } = self;
        let live = panel_live(bar, &dnd.model(), auto);
        match popup.body_mut() {
            Some(PopupBody::Quick(q)) => {
                let before = counting_entry(q);
                let action = f(q, &live);
                log_countdown(before, q);
                action
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Carries out what the model asked for: a command spawned, a repaint, the panel closed, or the
    /// hand-off to the Bluetooth wiring; the asks of do-not-disturb and Shield come back as an `Out`
    /// (the root maps it). The one place an action is done.
    pub(crate) fn quick_action(&mut self, action: QuickAction) -> Out {
        match action {
            QuickAction::Nothing => {}
            QuickAction::Redraw => self.quick_refresh(),
            QuickAction::Close => self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Escape),
            QuickAction::Run { argv, what } => run_each(self, &[(argv, what)]),
            QuickAction::RunEach(each) => run_each(self, &each),
            QuickAction::PortalLogin => crate::features::portal::login(self),
            QuickAction::NightLight => crate::features::auto::night_toggle_now(self),
            QuickAction::Center(ask) => self.quick_center(ask),
            QuickAction::RunAndClose { argv, what } => {
                start(self, How::Scoped, &argv, &what);
                self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Activated);
            }
            QuickAction::RunSecret { argv, what } => {
                // The open password field handed to nmcli (`quick_spawn_secret`), then the panel repainted.
                let App { popup, exec, .. } = &mut *self;
                if let Some(PopupBody::Quick(q)) = popup.body_mut()
                    && let Some(line) = quick_spawn_secret(exec.as_ref(), q, &argv, &what)
                {
                    log(&line);
                }
                self.quick_refresh();
            }
            // The acting connection (bt_app.rs), opened for a call when BlueZ has an adapter.
            QuickAction::Bluetooth(orders) => {
                self.bt_run(orders);
                self.quick_refresh();
            }
            // The one path (`notify/app.rs`): persisted, given to the server; it repaints this panel.
            QuickAction::ToggleDnd => return Out::ToggleDnd,
            // Shield mode (shield/app/mod.rs): a switch repaints through its publish (the row says `…`); an
            // allow or a refusal changes only the panel's own state, repainted by the root: one paint either way.
            QuickAction::Shield(ask) => return Out::Shield(ask, self.bar.shield),
            QuickAction::ChargeLimit(full) => {
                if self.battery.ask_charge_limit(full) {
                    log("quick: charge limit asked");
                }
            }
            // The detail's choice, as the CLI would send it (`notify/app.rs`).
            QuickAction::Dnd(c) => {
                let until = self.bar.config.quick.dnd_until_hm();
                match dnd_request(c, until, alpheus_common::local_time::unix_secs() as i64) {
                    Some(r) => match self.map_notify(notify_verb(&r, &self.bar.config, alpheus_common::local_time::unix_secs())) {
                        Reply::Error(m) => log(&format!("quick: do not disturb refused ({m})")),
                        _ => log(&format!("quick: do not disturb {}", dnd_word(c, until))),
                    },
                    None => log("quick: do not disturb refused (no such local time)"),
                }
                self.quick_refresh();
            }
        }
        Out::Nothing
    }

    /// Spawns `argv` through the daemon's executor, never waiting: `spawn_logged`.
    pub(crate) fn quick_spawn(&mut self, argv: &[String], what: &str) {
        match checked_line(argv, what) {
            Ok(argv) => start(self, How::Bare, &argv, what),
            Err(line) => line.iter().for_each(|l| log(l)),
        }
    }

    /// After anything that may change what the panel shows (a key, a press, a sound or profile
    /// message, a do-not-disturb change, a re-read): fitted, rebuilt and painted (`Popups::draw`
    /// commits nothing when the rows did not change), the timer re-synced. Nothing left to show:
    /// the panel closes. The read of the blocked devices the panel then wants is asked of Shield by
    /// `map_quick` (`Out::refresh`); a repaint that cannot start one calls this alone.
    pub(crate) fn quick_refresh(&mut self) {
        if !self.popup.quick().is_some() {
            return;
        }
        let rows = {
            let App { popup, bar, dnd, auto, .. } = &mut *self;
            let live = panel_live(bar, &dnd.model(), auto);
            match popup.body_mut() {
                Some(PopupBody::Quick(q)) => {
                    let before = counting_entry(q);
                    q.fit(&live);
                    log_countdown(before, q);
                    if q.is_empty(&live) { None } else { Some(quick::rows(&live, q)) }
                }
                _ => None,
            }
        };
        match rows {
            Some(r) => self.popup.host_mut().repaint(PopupKind::QUICK, r),
            None => self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::ItemGone),
        }
        self.quick.timer_sync(&self.popup, self.loop_handle.as_ref());
        self.quick.wifi_sync(&self.popup);
        self.quick_bt_sync();
        self.quick.vpn_sync(&self.popup);
    }

    /// The follower's `outcome` (`followed`), logged; the tap and the timer then
    /// follow it: re-armed on its deadline while it waits (it may move to ACTIVATION_BOUND), both
    /// let go once it ended.
    pub(super) fn quick_follow(&mut self, outcome: Outcome) {
        let App { exec, quick, .. } = self;
        for line in followed(exec.as_ref(), &mut quick.wifi_follow, outcome) {
            log(&line);
        }
        self.quick.wifi_sync(&self.popup);
        self.quick.timer_sync(&self.popup, self.loop_handle.as_ref());
    }

    /// The timer fired (calloop callback; its source is dropped): the slider levels that waited
    /// for their window sent, the due re-reads, then a refresh.
    pub(crate) fn quick_tick(app: &mut App, now: Instant) {
        app.quick.timer.fired();
        // The devices' names only for a re-read that is due: no String cloned on the other ticks.
        let (mut due, device, kbd) = if let Some(PopupBody::Quick(q)) = app.popup.body_mut() {
            let due = q.due(now);
            let device = due.backlight.then(|| q.backlight.as_ref().map(|b| b.device.clone())).flatten();
            let kbd = due.kbd.then(|| q.kbd.as_ref().map(|k| k.device.clone())).flatten();
            (due, device, kbd)
        } else {
            // No panel: a followed attempt's timeout.
            if let Some(outcome) = app.quick.wifi_follow.as_mut().map(|f| f.due(now)) {
                app.quick_follow(outcome);
            }
            return;
        };
        for (what, why) in [("wifi", &due.wifi_failed), ("vpn", &due.vpn_failed)] {
            if let Some(why) = why {
                log(&format!("quick: {what} connection failed ({why})"));
            }
        }
        // A Bluetooth call's deadline: its pairing cancelled, its answer forgotten, `failed`.
        for line in &due.bt_logs {
            log(line);
        }
        app.bt_run(std::mem::take(&mut due.bt_orders));
        for a in &due.run {
            let QuickAction::Run { argv, what } = a else {
                let out = app.quick_action(a.clone());
                app.map_quick(out);
                continue;
            };
            app.quick_spawn(argv, what);
        }
        // The device shown, re-read: one failed read keeps the row.
        let dir = &app.bar.config.osd.backlight_dir;
        // `then` gives Some(..) only for a re-read that is due; `map_or` reads the device when there
        // is one and says it is `Gone` when there is none.
        let level = due.backlight.then(|| device.as_deref().map_or(Reread::Gone, |d| backlight::reread(dir, d)));
        let kbd_dir = &app.bar.config.quick.kbd_backlight_dir;
        let kbd_level = due.kbd.then(|| kbd.as_deref().map_or(KbdReread::Gone, |d| kbd_backlight::reread::reread(kbd_dir, d)));
        let airplane = due.airplane.then(|| airplane_at_open(&app.bar.config.quick));
        // One entry per toggle: Some(its state, read now) when its re-read is due, else None.
        let states = Toggle::ALL.map(|t| due.toggles[t.index()].then(|| toggle_state(&app.bar.config.quick, t)));
        if due.shield_failed {
            app.map_quick(Out::FailedDue);
        }
        if let Some(PopupBody::Quick(q)) = app.popup.body_mut() {
            if let Some(level) = level {
                q.set_backlight(level);
            }
            if let Some(level) = kbd_level {
                q.set_kbd_reread(level);
            }
            // A read with no radio left hides the row.
            if let Some(a) = airplane {
                q.set_airplane(a);
            }
            for (t, on) in Toggle::ALL.into_iter().zip(states).filter_map(|(t, on)| Some((t, on?))) {
                q.set_toggle(t, on);
            }
        }
        app.quick_refresh();
    }

    /// The panel is closing (`popup_close`, before its body goes): the slider levels still waiting
    /// for their window are sent now, never lost; an attempt on a new network handed to the follower,
    /// the D-Bus thread's reading left as it is (never Closed in between).
    pub(crate) fn quick_flush(&mut self) {
        let (leaving, waiting, follow) = match self.popup.body_mut() {
            Some(PopupBody::Quick(q)) => (q.bt_leaving(), q.flush(), WifiFollow::leaving(&mut q.wifi)),
            _ => return,
        };
        if follow.is_some() {
            self.quick.wifi_follow = follow;
        }
        // A code question rejected, the pairing cancelled, discovery stopped while
        // the connection still exists (`quick_closed` then unregisters the agent and closes it).
        self.bt_run(leaving);
        for a in waiting {
            if let QuickAction::Run { argv, what } = a {
                self.quick_spawn(&argv, &what);
            }
        }
    }

    /// The panel went, whatever closed it (`popup_close`), or never opened: the sound thread back
    /// to its own scope, the timer gone, unless an attempt is still followed (then the Wi-Fi stays
    /// read and the timer stays on that attempt's deadline alone).
    pub(crate) fn quick_closed(&mut self) -> Out {
        self.quick.verb_opened = None;
        if let Some(tap) = &self.quick.sound_tap {
            tap.close();
        }
        if let Some(tap) = &self.quick.wifi_tap {
            wifi_closed(tap, self.quick.wifi_follow.as_ref());
        }
        // Nothing of Bluetooth outlives the panel: the D-Bus thread reads nothing, the agent goes.
        if let Some(tap) = &self.quick.bt_tap {
            tap.set(BtScope::Closed);
        }
        self.quick.bt_close(self.loop_handle.as_ref());
        // Nothing of the VPNs outlives the panel either (no follower: its attempt goes with it).
        if let Some(tap) = &self.quick.vpn_tap {
            tap.set(VpnScope::Closed);
        }
        let at = self.quick.wifi_follow.as_ref().map(WifiFollow::deadline);
        self.quick.timer.sync_opt(self.loop_handle.as_ref(), at, App::quick_tick);
        // Nothing of the blocked devices outlives the panel: the root has Shield forget its listing.
        Out::Forget
    }
}

/// The row the panel's session countdown is on, if one runs.
fn counting_entry(q: &Quick) -> Option<PowerEntry> {
    q.counting().map(|c| PowerEntry::Session(c.session))
}

/// Logs the countdown's start or cancel across a call, with the ⏻ menu's fixed lines
/// (`power: countdown power off`, `power: countdown cancelled`). Its end logs nothing here: the
/// run is logged by `spawn_logged`.
fn log_countdown(before: Option<PowerEntry>, q: &Quick) {
    if let Some(line) = countdown_log(before, counting_entry(q), PowerAction::Nothing) {
        log(&line);
    }
}
