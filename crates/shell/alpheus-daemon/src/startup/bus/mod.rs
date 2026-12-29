//! The session bus on the daemon: the one connection every client rides (`BusApp`).
//!
//! It also has the rule that decides who opens it, and the one fan-out (`bus_output`) that tells
//! the features what it delivered, in the order of `BUS_ORDER`.
//!
//! Never:
//! - open a second connection, or reconnect once it closed: whoever needs the bus first opens it
//!   and the others join (`one_connection_at_most_whoever_asks_first`);
//! - reorder `BUS_ORDER` without the reason: it is the contract
//!   (`bus_order_is_the_documented_order`);
//! - arm the timer except while a call is pending, or queue the same idle callback twice;
//! - add a thread.
//!
//! See: docs/ARCHITECTURE.md ("One session bus owner"), docs/decisions.md ("A closed session bus is
//! never reconnected", "One session bus, one fan-out").

mod order;

use crate::features::notify::{Notifications, SessionConn};
use crate::features::notify::{NotifyService, Posting};
use crate::features::tray::{tray_icons_redraw, tray_menu_closed, tray_menu_gone_with_bus, tray_menu_open};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_session_bus::conn::bus_output::BusOutput;
use alpheus_session_bus::conn::bus_user::BusUser;
use alpheus_session_bus::conn::hosting::{Host, host};
use alpheus_session_bus::follow::mpris::Mpris;
use alpheus_session_bus::wire::session_bus::SessionBus;
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_vocab::notify::incoming::Incoming;
use order::{BUS_ORDER, BusStep};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode as Trigger, PostAction};
use std::path::PathBuf;
use std::time::Instant;

/// The session bus as `App` holds it: the connection, its timer and its bookkeeping.
pub(crate) struct BusApp {
    /// None before the first client opens it, after a failed attempt, and once the bus closed
    /// (never reconnected).
    conn: Option<SessionConn>,
    /// Armed only while one of the connection's calls is pending (2 s); never at rest.
    timer: DeadlineTimer,
    /// `open_bus` already ran, successfully or not: never a second connection nor a second attempt.
    tried: bool,
    /// An idle callback is queued to route what a void call's flush drained (`take_deferred`).
    deferred_queued: bool,
    /// An idle callback is queued to route what waits in the bus's `ready` with no fd event to
    /// announce it: answers a flush drained, or that the settle rounds left after a burst.
    ready_queued: bool,
    /// The door a notice goes through, and the one sync of a pass: with the connection whose server
    /// it runs on.
    notify: NotifyService,
}

/// A failure line of `open_bus`: the appearance's says the mode falls back to dark; the media
/// module simply is not there.
fn open_failed(who: BusUser, what: &str) -> String {
    match who {
        BusUser::Tray => format!("tray: {what}"),
        BusUser::Appearance => format!("appearance: {what}; dark"),
        BusUser::Media => format!("media: {what}"),
        BusUser::Notifications => format!("notifications: {what}"),
        BusUser::Failed => format!("failed: {what}"),
    }
}

/// `SessionBus::session()` itself found nothing to connect to: the one case that is really "no
/// session bus".
fn no_session_bus(e: &(dyn std::error::Error + 'static)) -> String {
    format!("no session bus ({})", alpheus_base::log::error_word(e))
}

/// The connection succeeded, but duplicating its fd for the event loop failed: a different step
/// than `no_session_bus`, and a line of its own, so the log says which of the two failed.
fn watch_fd_failed(e: &(dyn std::error::Error + 'static)) -> String {
    format!("connected, but could not watch the session bus's fd ({})", alpheus_base::log::error_word(e))
}

impl BusApp {
    /// No connection, nothing armed. Written out (not derived) so the guardrail that lists every
    /// timer still counts this one.
    pub(crate) fn new() -> BusApp {
        BusApp {
            conn: None,
            timer: DeadlineTimer::new(),
            tried: false,
            deferred_queued: false,
            ready_queued: false,
            notify: NotifyService::new(),
        }
    }

    /// Whether an idle callback waits for the loop (a deferred or a ready routing): the loop does
    /// not block on its next dispatch then.
    pub(crate) fn idle_queued(&self) -> bool {
        self.deferred_queued || self.ready_queued
    }

    pub(crate) fn conn(&self) -> Option<&SessionConn> {
        self.conn.as_ref()
    }

    /// Lends the media consumer's players to `f`; with no consumer `f` never runs. A read: nothing is
    /// sent, so no flush and no sync follow (`App::mpris_do` is the path of a call).
    pub(crate) fn read_players(&self, f: &mut dyn FnMut(&alpheus_sources::session::players::Players)) {
        if let Some(media) = self.conn.as_ref().and_then(SessionConn::media) {
            f(media.players());
        }
    }

    pub(crate) fn conn_mut(&mut self) -> Option<&mut SessionConn> {
        self.conn.as_mut()
    }

    pub(crate) fn media(&self) -> Option<&Mpris> {
        self.conn.as_ref().and_then(SessionConn::media)
    }

    pub(crate) fn notifications(&self) -> Option<&Notifications> {
        self.conn.as_ref().and_then(SessionConn::notifications)
    }

    /// The notification service, for the pass and the clicks; a poster goes through `post`.
    pub(crate) fn notify_mut(&mut self) -> &mut NotifyService {
        &mut self.notify
    }

    /// A notice for the server, through the service: its id, 0 when it was dropped, the name is not
    /// held or there is no server. One borrow of the bus, whoever posts.
    pub(crate) fn post(&mut self, n: Incoming, how: Posting) -> u32 {
        match self.conn.as_mut() {
            Some(conn) => self.notify.post(conn, n, how),
            None => 0,
        }
    }

    /// A change on the bar's side, through the service, on the server (nothing with none).
    pub(crate) fn act(&mut self, f: impl FnOnce(&mut Notifications)) {
        if let Some(conn) = self.conn.as_mut() {
            self.notify.act(conn, f);
        }
    }

    pub(crate) fn host(&self, wanted: bool) -> Host {
        host(wanted, self.conn.is_some(), self.tried)
    }

    /// Whether the tray module carries the connection: the clients' log lines say "the tray's
    /// session bus" then, "the bar's" otherwise (the words the headless suite reads).
    pub(crate) fn carries_tray(&self) -> bool {
        self.conn.as_ref().is_some_and(|c| c.tray().is_some())
    }

    /// The session bus closed: logged once per client that lost it, the connection dropped and
    /// never reconnected (docs/decisions.md, "A closed session bus is never reconnected").
    fn close(&mut self) {
        let Some(conn) = self.conn.take() else { return };
        if conn.tray().is_some() {
            log("tray: the session bus closed; the tray stays empty");
        }
        // With the tray, the portal says nothing of the close (it never did).
        if conn.follows_portal() && conn.tray().is_none() {
            log("appearance: the session bus closed; the mode stays as it is");
        }
        if conn.media().is_some() {
            log("media: the session bus closed");
        }
        if conn.notifications().is_some() {
            log("notifications: the session bus closed");
        }
        if conn.failed().is_some() {
            log("failed: the session bus closed");
        }
    }
}

/// Runs `each` on every step of `order` the output wants, in order, each under its own panic guard:
/// one step's panic loses that client's update, never the others' nor the bar's.
fn through(order: &[BusStep], out: &mut BusOutput, menu_open: bool, mut each: impl FnMut(BusStep, &mut BusOutput)) {
    for &step in order {
        if step.wanted(out, menu_open) {
            crate::shell::guard::guarded("bus step", || each(step, out));
        }
    }
}

impl App {
    /// The pass of a loop iteration, run twice (before and after the settle): every notice, act and
    /// bus output of the iteration, synced once. What the server kept is routed now (an idle queued
    /// after the dispatch would wait for the next event), then the bubbles and the panel are synced
    /// from what was marked, with the bus's timer. A panic loses this pass's sync, not the bar.
    pub(crate) fn notify_pass(&mut self) {
        crate::shell::guard::guarded("notify refresh", || {
            crate::features::notify::refresh(
                self,
                |app| app.bus.notify_mut(),
                |app| {
                    if let Some(out) = app.bus.conn_mut().map(|c| c.take_deferred()) {
                        app.bus_output(out);
                    }
                },
                |app, changed| {
                    app.bus_sync();
                    if changed.bubbles() {
                        app.bubbles_sync();
                    }
                    if changed.panel() {
                        app.panel_refresh();
                    }
                },
            );
        });
    }

    /// Opens the session bus, once whatever happens (`bus.tried`), for `who` (its failure lines are
    /// that client's). Its fd goes in the loop, level-triggered, and the source removes itself once
    /// the connection is gone (bus closed). The tray's watcher and host start separately.
    pub(crate) fn open_bus(&mut self, who: BusUser) -> bool {
        self.bus.tried = true;
        let Some(handle) = self.loop_handle.clone() else { return false };
        let bus = match SessionBus::session() {
            Ok(b) => b,
            Err(e) => {
                log(&open_failed(who, &no_session_bus(&e)));
                return false;
            }
        };
        let mut conn = SessionConn::new(bus);
        let fd = match conn.watch_fd() {
            Ok(fd) => fd,
            Err(e) => {
                log(&open_failed(who, &watch_fd_failed(&e)));
                return false;
            }
        };
        let inserted = handle.insert_source(Generic::new(fd, Interest::READ, Trigger::Level), |_, _, app: &mut App| {
            app.bus_readable();
            Ok(if app.bus.conn.is_some() { PostAction::Continue } else { PostAction::Remove })
        });
        if inserted.is_err() {
            log(&open_failed(who, "event loop refused the session bus source"));
            return false;
        }
        self.bus.conn = Some(conn);
        true
    }

    /// The tray module, once, at startup (`wanted`: in `modules`): the first client, so it opens
    /// the bus. No session bus: the line, the tray stays empty, never retried.
    pub(crate) fn start_tray(&mut self, wanted: bool) {
        match self.bus.host(wanted) {
            Host::Nothing | Host::NoBus => {}
            Host::OnBus | Host::OwnBus => {
                if self.bus.conn().is_none() && !self.open_bus(BusUser::Tray) {
                    return;
                }
                if let Some(conn) = self.bus.conn_mut() {
                    conn.start_tray(PathBuf::from("/proc"));
                }
                log("tray: on the session bus");
                // The startup calls are pending: the deadline timer is armed for them.
                self.bus_output(BusOutput::default());
            }
        }
    }

    /// The media module, once, at startup (`wanted`: in `modules`).
    pub(crate) fn start_media(&mut self, wanted: bool) {
        match self.bus.host(wanted) {
            Host::Nothing => {}
            Host::NoBus => log("media: no session bus"),
            Host::OnBus | Host::OwnBus => {
                if self.bus.conn().is_none() && !self.open_bus(BusUser::Media) {
                    return;
                }
                if let Some(conn) = self.bus.conn_mut() {
                    conn.start_media(&self.bar.config.media, alpheus_status::media::view);
                }
                log(if self.bus.carries_tray() { "media: on the tray's session bus" } else { "media: on the bar's session bus" });
                // Its ListNames is pending: the deadline timer is armed for it.
                self.bus_output(BusOutput::default());
            }
        }
    }

    /// The session bus's fd is readable (calloop callback).
    pub(crate) fn bus_readable(&mut self) {
        let Some(conn) = self.bus.conn.as_mut() else { return };
        let out = conn.on_readable();
        self.bus_output(out);
    }

    /// The deadline timer fired (calloop callback; the timer's source is dropped by the loop).
    pub(crate) fn bus_deadline(app: &mut App, now: Instant) {
        app.bus.timer.fired();
        let Some(conn) = app.bus.conn.as_mut() else { return };
        let out = conn.on_deadline(now);
        app.bus_output(out);
    }

    /// Runs `f` on the media consumer with its connection's outbox. This is the one path for every
    /// media call: a click's control, and the popup's `Seeked` rule, position reads and pin. With
    /// no media module, nothing happens. Nothing is routed from inside this call: what the flush
    /// drained is kept for the idle callback that `bus_sync` queues.
    pub(crate) fn mpris_do(&mut self, f: impl FnOnce(&mut Mpris, &mut SessionBus)) {
        let Some(conn) = self.bus.conn.as_mut().filter(|c| c.media().is_some()) else { return };
        conn.media_do(f);
        self.bus_sync();
    }

    /// Runs after every bus callback. It queues an idle callback for the answers the connection
    /// kept (`has_deferred`) and for the answers left waiting with no fd event to announce them
    /// (`has_ready`: a burst past the settle rounds); it syncs the deadline timer with the pending
    /// calls (none pending, no timer).
    pub(crate) fn bus_sync(&mut self) {
        let has_deferred = self.bus.conn.as_ref().is_some_and(SessionConn::has_deferred);
        if let Some(handle) = &self.loop_handle
            && claim(&mut self.bus.deferred_queued, has_deferred)
        {
            handle.insert_idle(|app| {
                app.bus.deferred_queued = false;
                let Some(conn) = app.bus.conn.as_mut() else { return };
                let out = conn.take_deferred();
                app.bus_output(out);
            });
        }
        // The answers left in `ready` after a burst past the settle rounds: the socket was read
        // already, so no fd event will come for them, and an idle callback reads them instead.
        let has_ready = self.bus.conn.as_ref().is_some_and(SessionConn::has_ready);
        if let Some(handle) = &self.loop_handle
            && claim(&mut self.bus.ready_queued, has_ready)
        {
            handle.insert_idle(|app| {
                app.bus.ready_queued = false;
                app.bus_readable();
            });
        }
        let deadline = self.bus.conn.as_ref().and_then(SessionConn::next_deadline);
        self.bus.timer.sync_opt(self.loop_handle.as_ref(), deadline, App::bus_deadline);
    }

    /// What the bus delivered, told to the features in the order of `BUS_ORDER`.
    pub(crate) fn bus_output(&mut self, mut out: BusOutput) {
        let menu_open = self.menu.target.is_some();
        through(&BUS_ORDER, &mut out, menu_open, |step, out| self.bus_step(step, out));
    }

    fn bus_step(&mut self, step: BusStep, out: &mut BusOutput) {
        match step {
            BusStep::Closed => self.bus.close(),
            BusStep::Portal => {
                if let Some(mode) = out.appearance {
                    self.portal_said(mode);
                }
            }
            BusStep::Media => {
                if let Some(view) = out.media.take() {
                    self.media_view(view);
                }
            }
            BusStep::Notifications => {
                let Some(view) = out.notifications else { return };
                let was_serving = self.bar.notifications.is_some_and(|b| b.serving);
                self.notify_view(view);
                // The name was just acquired: a battery alert held back for want of a server goes out now.
                if view.serving
                    && !was_serving
                    && let crate::features::battery::Out::Notice(n) = self.battery.on_reading(None, true)
                {
                    self.bus.post(*n, Posting::PLAIN);
                }
            }
            BusStep::UserUnits => {
                if let Some(count) = out.user_units {
                    self.failed_user(count);
                }
            }
            BusStep::Bubbles => self.bus.notify_mut().mark_bubbles(),
            BusStep::TrayIcons => tray_icons_redraw(self),
            BusStep::MenuGone => tray_menu_gone_with_bus(self),
            BusStep::MenuClosed => tray_menu_closed(self, out.menu_path_changed),
            BusStep::MenuOpen => {
                if let Some(key) = out.open_menu.take() {
                    tray_menu_open(self, &key);
                }
            }
            BusStep::MenuChanged => self.menu_layout_changed(),
            BusStep::MediaPopup => self.media_popup_refresh(),
            BusStep::Panel => self.bus.notify_mut().mark_panel(),
            BusStep::Sync => self.tray_sync(),
        }
    }
}

/// Whether to queue an idle callback: when there is something and none is queued already. True
/// marks it queued.
fn claim(queued: &mut bool, has: bool) -> bool {
    let claim = has && !*queued;
    *queued |= claim;
    claim
}

#[cfg(test)]
mod tests;
