//! What the quiet leaves answered, mapped by the root: one `map_<feature>` per leaf.
//!
//! Its arms are at most five lines, and the calls into the other features are made here and
//! nowhere else. The dispatch
//! sites (the socket, the mail, the timers, the popups) call the leaf's field and hand its answer
//! to the mapper.
//!
//! Never: put a leaf's own logic here; it returns an `Out` and this file does what the `Out` asks.
//!
//! See: docs/ARCHITECTURE.md ("Leaves"), docs/decisions.md ("The quiet features are leaves").

use crate::features::auto::{Ask, carry_out};
use crate::features::captures::{PickOut, SelectOut};
use crate::features::displays::Out as DisplaysOut;
use crate::features::dnd::{Out as DndOut, muted_bell, sharing_enabled};
use crate::features::failed::start_plan;
use crate::features::launcher::Out as LauncherOut;
use crate::features::notify::{Out as NotifyOut, Posting, plain_notice, serving};
use crate::features::osd::{Out as OsdOut, osd_expire};
use crate::features::privacy::{Follow, Out as PrivacyOut};
use crate::features::quick::Out as QuickOut;
use crate::features::shield::Out as ShieldOut;
use crate::features::shield::ShieldApp;
use crate::features::wallpaper::Out as WallpaperOut;
use crate::shell::popup::popup_close::PopupClose;
use crate::startup::route::shield::ask_shield;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_notify::config_errors::Out as ConfigOut;
use alpheus_notify::failed::{Notice, Out as FailedOut};
use alpheus_session_bus::conn::bus_output::BusOutput;
use alpheus_session_bus::conn::bus_user::BusUser;
use alpheus_session_bus::follow::user_units::UserUnits;
use alpheus_session_bus::wire::session_bus::SessionBus;
use alpheus_shield::auto::Order;
use std::time::Instant;

/// Most links of a quick panel's chain of answers: each arm answers what follows it, and a chain
/// that never reaches `Nothing` is a bug, cut here instead of looping the bar.
const MAX_CHAIN: usize = 8;

/// The server's center is told do-not-disturb moved.
fn tell_dnd(n: &mut crate::features::notify::Notifications, on: bool) {
    n.act(|c| {
        c.set_dnd(on);
        Vec::new()
    });
}

/// Runs `each` on `out`, then on what it answered, until `Nothing` or `MAX_CHAIN` links.
pub(super) fn chain(mut out: QuickOut, mut each: impl FnMut(QuickOut) -> QuickOut) {
    for _ in 0..MAX_CHAIN {
        out = each(out);
        if out == QuickOut::Nothing {
            return;
        }
    }
    log("quick: chain bound");
}

impl App {
    /// What the quick panel asked of the others, in its `Out`'s order: Shield's view made fresh before
    /// a panel is built, then the open's second half; the Shield row's ask, the `failed` that ended,
    /// the listing that goes; do-not-disturb's row; a repaint; and, last, the read of the blocked
    /// devices the panel wants. Each arm answers what follows it (`QuickApp::then` ends the chain).
    pub(crate) fn map_quick(&mut self, out: QuickOut) {
        let now = Instant::now();
        chain(out, |out| {
            let next = match out {
                QuickOut::Nothing => QuickOut::Nothing,
                QuickOut::Open { watched, panel_open, open } => {
                    let fresh = self.shield.as_mut().map(|s| s.before_panel(watched, panel_open, now));
                    if let Some(said) = fresh {
                        self.map_shield(said);
                    }
                    self.quick_open(open)
                }
                QuickOut::Shield(ask, before) => {
                    let said = self.shield.as_mut().map(|s| s.ask(ask, before, now));
                    if let Some(said) = said {
                        self.map_shield(said);
                    }
                    QuickOut::after_shield(before, self.bar.shield)
                }
                QuickOut::FailedDue => {
                    let said = self.shield.as_mut().map(|s| s.failed_due(now));
                    if let Some(said) = said {
                        self.map_shield(said);
                    }
                    QuickOut::Nothing
                }
                QuickOut::Forget => {
                    self.shield.iter_mut().for_each(|s| s.forget_listing());
                    QuickOut::Nothing
                }
                QuickOut::ToggleDnd => {
                    drop(self.map_notify(NotifyOut::DndToggle("quick")));
                    QuickOut::Nothing
                }
                QuickOut::Refresh => {
                    self.quick_refresh();
                    QuickOut::Nothing
                }
                QuickOut::ReadWanted => {
                    let said = self.shield.as_mut().map(|s| s.panel_wants_read(true));
                    if let Some(said) = said {
                        self.map_shield(said);
                    }
                    QuickOut::Nothing
                }
            };
            self.quick.then(next, &mut self.popup)
        });
    }

    /// What the launcher answered: the Shield picker's chosen device goes to Shield, the answer to the
    /// waiting client, once the box is closed.
    pub(crate) fn map_launcher(&mut self, out: LauncherOut) {
        let LauncherOut::ShieldPicked { ids, reply, pending } = out else { return };
        let picked = self.shield.as_mut().map(|s| s.picked(&ids, reply, Instant::now()));
        let (answer, out) = picked.unwrap_or_else(|| (ShieldApp::picked_off(), ShieldOut::default()));
        self.map_shield(out);
        if let Some(p) = pending {
            p.reply(&answer);
        }
    }

    /// What a change of what is shown asked: the bar is redrawn after this pass, the open popup is
    /// repainted or closed, the timer is synced, and do-not-disturb and the hooks are told. The timer
    /// is synced first, then do-not-disturb (a guardrail pins the order).
    pub(crate) fn map_privacy(&mut self, out: PrivacyOut) {
        let PrivacyOut::Changed { follow, sharing } = out;
        self.dirty = true;
        match follow {
            Follow::Refresh => {
                let rows = self.privacy.render();
                self.popup_paint(rows);
            }
            Follow::Close => self.popup_close(PopupClose::NothingCaptured),
            Follow::Nothing => {}
        }
        self.privacy_timer_sync();
        let out = self.dnd.sharing_follow(sharing_enabled(&self.bar.config), sharing);
        self.map_dnd(out);
        self.hooks_capture();
    }

    /// Carries out what the automatic behaviours ordered: the commands now (`carry_out`), then the
    /// Shield switches (asked of Shield; its answer goes back to the machine as the command's start
    /// or its refusal), the players' controls and the bubbles through the server.
    pub(crate) fn map_auto(&mut self, orders: Vec<Order>) {
        let serving = serving(self.notifications());
        let exec = self.exec.clone();
        for ask in carry_out(&*exec, orders, serving) {
            match ask {
                Ask::Bubble(n) => drop(self.bus.post(n, Posting::PLAIN)),
                Ask::Shield(on) => ask_shield(self.shield.as_mut(), &mut self.auto, on).into_iter().for_each(|out| self.map_shield(out)),
                Ask::Player { unique, control } => self.mpris_do(|mpris, out| mpris.control_player(out, &unique, control)),
            }
        }
    }

    /// What the notifications module asked: do-not-disturb moves through its leaf and the answer is
    /// mapped (`map_dnd`), Clear all goes through the server, a refusal is the reply (`Done` else).
    /// The entries are the socket, the tools menu, the quick panel's detail and the panel's row.
    pub(crate) fn map_notify(&mut self, out: NotifyOut) -> Reply {
        match out {
            NotifyOut::Reply(reply) => return reply,
            NotifyOut::Dnd(verb, until) => {
                let out = self.dnd.verb(verb, until);
                self.map_dnd(out);
            }
            NotifyOut::Clear => self.clear_notifications(),
            NotifyOut::DndToggle(who) => {
                let (on, out) = self.dnd.toggle();
                self.map_dnd(out);
                log(&format!("{who}: do not disturb {}", if on { "on" } else { "off" }));
            }
        }
        Reply::Done
    }

    /// What the configuration errors answered: a bubble goes through the service.
    pub(crate) fn map_config_errors(&mut self, out: ConfigOut) {
        if let ConfigOut::Notice(n) = out {
            self.bus.post(*n, Posting::PLAIN);
        }
    }

    /// What do-not-disturb answered: the server and the hooks hear an on/off change, the muted bell
    /// shows it without a server, the quick row follows, the end's timer moves to the model's end.
    pub(crate) fn map_dnd(&mut self, out: DndOut) {
        match out {
            DndOut::Nothing => {}
            DndOut::Timer => {
                let now = alpheus_common::local_time::unix_secs();
                self.dnd.sync_end(self.loop_handle.as_ref(), now, |app: &mut App, _| {
                    // calloop dropped the source (`fired` first), then the wall clock decides.
                    app.dnd.fired();
                    let out = app.dnd.check_clock(sharing_enabled(&app.bar.config), alpheus_common::local_time::unix_secs());
                    app.map_dnd(out);
                });
            }
            DndOut::Changed { edge } => {
                if let Some(on) = edge {
                    // The server hears an on/off change (the quick row, the bell, a verb).
                    self.notify_act(move |n| tell_dnd(n, on));
                    self.hooks_dnd(on);
                }
                if muted_bell(self.notifications().is_some(), self.bar.notifications.is_some()) {
                    self.bell_without_server();
                }
                self.quick_refresh();
                self.map_dnd(DndOut::Timer);
            }
        }
    }

    /// Starts the user manager's count, once, at startup (`wanted`: a module asks for it), on the
    /// session bus: opened here or joined. The leaf's plan (`failed::start_plan`) says whether to open
    /// it; without a module asking for it: nothing, no rule, no call.
    pub(crate) fn start_failed(&mut self, wanted: bool) {
        let subscribe = self.bar.config.failed.subscribe;
        if !start_plan(self.bus.host(wanted)) || (self.bus.conn().is_none() && !self.open_bus(BusUser::Failed)) {
            return self.failed_user_never();
        }
        if let Some(conn) = self.bus.conn_mut() {
            conn.start_failed(subscribe);
        }
        log(if self.bus.carries_tray() {
            "failed: the user manager on the tray's session bus"
        } else {
            "failed: the user manager on the bar's session bus"
        });
        // Its owner question is pending: the deadline timer is armed for it.
        self.bus_output(BusOutput::default());
    }

    /// Takes the user manager's count: it goes to the hooks, to the bar
    /// (which repaints only when the count changed) and to the notice.
    pub(crate) fn failed_user(&mut self, count: Option<u32>) {
        self.failed_user_settled();
        self.hooks.iter_mut().for_each(|h| h.on_message(&Msg::UserUnits(count), &*self.exec));
        if self.bar.apply(Msg::UserUnits(count)) {
            self.dirty = true;
        }
        self.failed_deliver(false);
    }

    /// The user manager answered once (an unknown count included): the notice may go.
    fn failed_user_settled(&mut self) {
        if let Some(notice) = self.failed_notice.as_mut() {
            notice.settle_user();
        }
    }

    /// No client will ask the user manager (`user_units = false`, no session bus, no link): the
    /// notice does not wait for it.
    pub(crate) fn failed_user_never(&mut self) {
        self.failed_user_settled();
    }

    /// Runs `f` on the user manager's count, flushed; what the flush drained comes back through
    /// the bus's deferred idle, never re-entrantly. With no client of the count, nothing.
    fn failed_do(&mut self, f: impl FnOnce(&mut UserUnits, &mut SessionBus)) {
        let Some(conn) = self.bus.conn_mut().filter(|c| c.failed().is_some()) else { return };
        conn.failed_do(f);
        self.bus_sync();
    }

    /// What the failed-units count asks after the bar applied a message: the user manager read once
    /// more when the system count was just read (`Msg::UnitsRead`), the notice settled and delivered
    /// when the system count arrived (`Msg::Units`).
    pub(crate) fn failed_after_bar(&mut self, read: bool, units: bool) {
        if read {
            self.failed_do(|u, out| u.on_units_read(out));
        }
        if units {
            self.failed_notice.iter_mut().for_each(Notice::settle_system);
            self.failed_deliver(false);
        }
    }

    /// `alpheus-launch --failed-refresh` (and the diagnostics tab's refresh), answered before the
    /// launcher's guard (`shell/socket/glue/mod.rs`): Done, also with the module off (nothing is
    /// there to read: no tap, no user client).
    pub(crate) fn failed_verb(&mut self, request: &Request) -> Reply {
        if matches!(request, Request::FailedRefresh) {
            self.failed_refresh();
        }
        Reply::Done
    }

    /// Reads both counts now, whatever the subscription: the system one by a poke of the D-Bus
    /// thread (its answer is a `UnitsRead`), the user one on this loop.
    pub(crate) fn failed_refresh(&mut self) {
        // With a tap, the thread's read answers `UnitsRead`, which reads the user count: one read
        // each. Without one (the module off the system bus), the user count is read here.
        if let Some(tap) = &self.units_tap {
            tap.poke();
        } else {
            self.failed_after_bar(true, false);
        }
    }

    /// Feeds the failed-units notice the bar's total (`again`: the server just started, so the last
    /// total seen once more; else the total changed, `Msg::Units` or the user manager's). Counts as
    /// given only while this daemon holds the name; before that it stays armed.
    pub(crate) fn failed_deliver(&mut self, again: bool) {
        let serving = serving(self.notifications());
        let Some(notice) = self.failed_notice.as_mut() else { return };
        if let FailedOut::Notice(n) = notice.deliver(again, alpheus_bar::state::failed::failed_total(&self.bar.failed), serving) {
            self.bus.post(*n, Posting::PLAIN);
        }
    }

    /// What the output manager answered: the timer follows its next deadline (none at rest), and the
    /// profiles the compositor accepted go to the hooks.
    pub(crate) fn map_displays(&mut self, out: DisplaysOut) {
        if let Some(d) = self.displays.as_mut() {
            d.sync(self.loop_handle.as_ref(), |app: &mut App, now| {
                // The controller's deadline passed (the timer's source is dropped).
                let Some(d) = app.displays.as_mut() else { return };
                let out = d.tick(&app.qh, now);
                app.map_displays(out);
            });
        }
        if let DisplaysOut::Applied(names) = out {
            for name in &names {
                self.hooks_displays(name);
            }
        }
    }

    /// A message that never passes the feed (the bell's view, the active player), told to the OSD.
    pub(crate) fn osd_hear(&mut self, m: &Msg) {
        let out = self.osd.heard(m, &self.bar.config, Instant::now());
        self.map_osd(out);
    }

    /// What the OSD answered: the row follows on the surface, or the surface goes; the hide timer
    /// follows the pill's deadline (none at rest).
    pub(crate) fn map_osd(&mut self, out: OsdOut) {
        match out {
            OsdOut::Nothing => {}
            OsdOut::Row { boxed, what } => self.osd_row(boxed, &what),
            OsdOut::Drop(why) => self.osd.drop_surface(why),
        }
        self.osd.sync(self.loop_handle.as_ref(), osd_expire);
    }

    /// What the selector answered: once it is gone the host is told, the memory it held goes back,
    /// and the capture that opened it gets the answer.
    pub(crate) fn map_select(&mut self, out: SelectOut) {
        if let SelectOut::Finished { output, answer, capture } = out {
            self.popup.host_mut().touch();
            alpheus_paint::memory::release_memory();
            self.select_finished(output, answer, capture);
        }
    }

    /// What the picker answered: once it is gone the host is told and the memory goes back; its
    /// answer, if it has one, goes to the capture that opened it.
    pub(crate) fn map_pick(&mut self, out: PickOut) {
        match out {
            PickOut::Nothing => {}
            PickOut::Closed { answer, capture } => {
                self.popup.host_mut().touch();
                alpheus_paint::memory::release_memory();
                self.capture_picked(capture, answer);
            }
            PickOut::Dropped => {
                self.popup.host_mut().touch();
                alpheus_paint::memory::release_memory();
            }
        }
    }

    /// What the wallpaper answered: the decode thread it asks for is started (and each start that
    /// ends at once hands back the next).
    pub(crate) fn map_wallpaper(&mut self, out: WallpaperOut) {
        match out {
            WallpaperOut::Nothing => {}
            WallpaperOut::Run(generation, intent) => self.wallpaper_run(Some((generation, intent))),
            WallpaperOut::Unreadable(reached, next) => {
                let words = if reached { "image unreadable, skipped" } else { "image unreadable" };
                _ = self.bus.post(plain_notice(words, ""), Posting::PLAIN);
                self.wallpaper_run(next);
            }
        }
    }
}
