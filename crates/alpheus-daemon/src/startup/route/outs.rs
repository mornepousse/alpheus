//! What the quiet leaves answered, mapped by the root: one `match` per leaf (arms of at most five
//! lines), the calls into the other features made here and nowhere else.
//!
//! Never: put a leaf's own logic here; it returns an `Out` and this file does what the `Out` asks.
//!
//! See: docs/ARCHITECTURE.md ("Leaves"), docs/decisions.md ("The quiet features are leaves").

use crate::actions::Button;
use crate::config::ModuleId;
use crate::features::config_errors::Out as ConfigOut;
use crate::features::dnd::{Out as DndOut, sharing_enabled};
use crate::features::notify::Posting;
use crate::features::failed::app::UserUnits;
use crate::features::failed::{Notice, Out as FailedOut};
use crate::log::write as log;
use crate::session_bus::bus::SessionBus;
use crate::session_bus::conn::BusOutput;
use crate::session_bus::hosting::{BusUser, Host};
use crate::state::Msg;
use crate::features::displays::app::{OutputsApp, Out as DisplaysOut, unavailable};
use crate::features::displays::control::Event;
use crate::features::displays::model::Head;
use crate::shell::socket::Conn;
use crate::shell::socket::glue::reply_guarded;
use crate::wayland::App;
use smithay_client_toolkit::reexports::client::QueueHandle;
use alpheus_common::launcher_ipc::{DndVerb, Reply, Request};
use std::time::Instant;

impl App {
    /// A bar click's command run, its failure said in a bubble once per module and button
    /// (`ConfigErrorsApp::click_result`).
    pub(crate) fn config_errors_click(&mut self, module: ModuleId, button: Button, argv: &[String]) {
        let result = crate::actions::run(self.exec.as_ref(), argv);
        let serving = self.notifications().is_some_and(|n| n.held());
        let out = self.config_errors.click_result(module, button, result, serving);
        self.config_errors_out(out);
    }

    /// What the configuration errors answered: a bubble goes through the service.
    pub(crate) fn config_errors_out(&mut self, out: ConfigOut) {
        if let ConfigOut::Notice(n) = out {
            self.bus.post(*n, Posting::PLAIN);
        }
    }

    /// Every user path (the bell's middle click, the panel's row, the quick row).
    pub(crate) fn set_dnd(&mut self, on: bool) {
        let out = self.dnd.set(on);
        self.dnd_out(out);
    }

    /// A launcher verb; `until` is the end `dnd_end_unix` allowed.
    pub(crate) fn dnd_verb(&mut self, verb: DndVerb, until: Option<u64>) {
        let out = self.dnd.verb(verb, until);
        self.dnd_out(out);
    }

    /// A capture's start or end (the privacy indicators changed).
    pub(crate) fn dnd_sharing_follow(&mut self) {
        let sharing = self.bar.privacy.shown().screen.active();
        let out = self.dnd.sharing_follow(sharing_enabled(&self.bar.config), sharing);
        self.dnd_out(out);
    }

    /// The wall clock against a timed end: by the timer and by every clock tick.
    pub(crate) fn dnd_check_clock(&mut self) {
        let out = self.dnd.check_clock(sharing_enabled(&self.bar.config), alpheus_common::local_time::unix_secs());
        self.dnd_out(out);
    }

    /// What do-not-disturb answered.
    pub(crate) fn dnd_out(&mut self, out: DndOut) {
        match out {
            DndOut::Nothing => {}
            DndOut::Timer => self.dnd_timer_sync(),
            DndOut::Changed { edge } => self.dnd_changed(edge),
        }
    }

    /// The model changed: the server and the hooks hear an on/off change, the muted bell shows it
    /// without a server, the quick row follows, the end's timer moves.
    fn dnd_changed(&mut self, edge: Option<bool>) {
        if let Some(on) = edge {
            self.notify_act(move |n| {
                n.act(|c| {
                    c.set_dnd(on);
                    Vec::new()
                });
            });
            self.hooks_dnd(on);
        }
        if self.notifications().is_none() && self.bar.notifications.is_some() {
            self.bell_without_server();
        }
        self.quick_refresh();
        self.dnd_timer_sync();
    }

    /// The end's timer, moved to the model's end.
    fn dnd_timer_sync(&mut self) {
        self.dnd.sync_end(self.loop_handle.as_ref(), alpheus_common::local_time::unix_secs(), App::dnd_tick);
    }

    /// The timer fired: calloop dropped it (`fired` first), then the wall clock decides.
    fn dnd_tick(app: &mut App, _: Instant) {
        app.dnd.fired();
        app.dnd_check_clock();
    }

    /// Starts the user manager's count, once, at startup (`wanted`: a module asks for it), on the
    /// session bus: opened here or joined. Without a module asking for it: nothing, no rule, no
    /// call.
    pub(crate) fn start_failed(&mut self, wanted: bool) {
        let subscribe = self.bar.config.failed.subscribe;
        match self.bus.host(wanted) {
            Host::Nothing => self.failed_user_never(),
            Host::NoBus => {
                log("failed: no session bus");
                self.failed_user_never();
            }
            Host::OnBus | Host::OwnBus => {
                if self.bus.conn().is_none() && !self.open_bus(BusUser::Failed) {
                    self.failed_user_never();
                    return;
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
        }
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
        let serving = self.notifications().is_some_and(|n| n.held());
        let Some(notice) = self.failed_notice.as_mut() else { return };
        if let FailedOut::Notice(n) = notice.deliver(again, crate::features::failed::total(&self.bar.failed), serving) {
            self.bus.post(*n, Posting::PLAIN);
        }
    }

    /// A manager `done`: the heads to the controller.
    pub(crate) fn displays_done(&mut self, heads: Vec<Head>) {
        self.displays_with(|d, qh, now| d.done(heads, qh, now));
    }

    /// One event to the controller (a configuration's answer).
    pub(crate) fn displays_event(&mut self, e: Event) {
        self.displays_with(|d, qh, now| d.event(e, qh, now));
    }

    /// The controller's deadline passed (the timer's source is dropped).
    fn displays_tick(app: &mut App, now: Instant) {
        app.displays_with(|d, qh, _| d.tick(qh, now));
    }

    /// Runs a step of the output manager, the timer following, then what it answered.
    fn displays_with(&mut self, step: impl FnOnce(&mut OutputsApp, &QueueHandle<App>, Instant) -> DisplaysOut) {
        let Some(d) = self.displays.as_mut() else { return };
        let out = step(d, &self.qh, Instant::now());
        self.displays_sync();
        self.displays_out(out);
    }

    /// What the output manager answered: the profiles the compositor accepted go to the hooks.
    fn displays_out(&mut self, out: DisplaysOut) {
        if let DisplaysOut::Applied(names) = out {
            names.iter().for_each(|name| self.hooks_displays(name));
        }
    }

    /// The timer on the controller's next deadline; none at rest.
    pub(crate) fn displays_sync(&mut self) {
        if let Some(d) = self.displays.as_mut() {
            d.sync(self.loop_handle.as_ref(), App::displays_tick);
        }
    }

    /// A displays verb from the launcher socket (`shell/socket/glue/mod.rs`).
    pub(crate) fn displays_verb(&mut self, request: &Request, conn: Conn) {
        let module_on = self.bar.config.modules.contains(&ModuleId::Displays);
        let handle = self.loop_handle.clone();
        let (reply, out) = match self.displays.as_mut() {
            Some(d) => d.verb_guarded(request, &self.qh),
            None => (Some(unavailable(module_on)), DisplaysOut::Nothing),
        };
        match (reply, self.displays.as_mut()) {
            (Some(reply), _) => reply_guarded(conn, &reply),
            (None, Some(d)) => d.wait(conn.into_pending(), handle.as_ref()),
            (None, None) => reply_guarded(conn, &unavailable(module_on)),
        }
        self.displays_sync();
        self.displays_out(out);
    }

    /// The try's client watch fired: true once nobody waits (the watch is removed). True when there
    /// are no displays at all, so a watch left behind removes itself.
    pub(crate) fn displays_client_check(&mut self) -> bool {
        self.displays.as_mut().is_none_or(|d| d.client_check())
    }

    /// The daemon stops.
    pub(crate) fn displays_shutdown(&mut self) {
        let Some(d) = self.displays.as_mut() else { return };
        d.shutdown(&self.qh, Instant::now());
    }

    /// The compositor stopped the manager: the timer goes, then everything else.
    pub(crate) fn displays_gone(&mut self) {
        if let Some(d) = self.displays.take() {
            d.gone(self.loop_handle.as_ref(), App::displays_tick);
        }
    }
}
