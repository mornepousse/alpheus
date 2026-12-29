//! The session connection and everything that rides on it (`SessionConn`).
//!
//! It is ONE connection, whether or not the tray module is on. It hosts the portal's follower
//! (`mode = "auto"`), the media module, the notifications server, the user manager's failed-units
//! count and the tray (a client like the others: `router::Tray`), in any combination. Whichever
//! needs it first opens it (`startup/bus.rs`) and the others join: never two connections.
//!
//! It is driven by the bar's loop (no thread). Once opened it stays open: no retry and no
//! teardown, since an idle connection costs nothing at rest. It routes what the bus delivers:
//! answers to whoever asked (by serial), signals to the client that claims them, incoming calls
//! to the notifications server or the tray's watcher, or refused.
//!
//! Calls and decoding are the typed allowlist (`wire::call`, `codec`), so this
//! file never names the dbus crate's calls. Never name a function `method_call` here: the
//! guardrails count that substring.
//!
//! Never:
//! - open a second connection, or reconnect after it closes (docs/decisions.md, "A closed session
//!   bus is never reconnected");
//! - add a thread or a timer: the answers a settle round left waiting are routed from one idle
//!   read (`answers_left_by_the_settle_rounds_are_routed_from_an_idle`,
//!   `nothing_resident_while_the_launcher_is_closed`).
//!
//! See: docs/features/media.md, docs/features/notifications.md, docs/features/themes.md,
//! docs/features/failed.md, docs/features/tray.md, docs/ARCHITECTURE.md ("Threads").

mod pump;
mod routing;
mod tray_side;

use crate::conn::bus_output::BusOutput;
use crate::follow::appearance::Appearance;
use crate::follow::mpris::Mpris;
use crate::follow::mpris::view_fn::ViewFn;
use crate::follow::user_units::UserUnits;
use crate::notify::no_centre::NoCentre;
use crate::notify::notifications::Notifications;
use crate::tray::router::Tray;
use crate::wire::session_bus::SessionBus;
use alpheus_common::theme::mode::Mode;
use alpheus_config::modules::media_config::MediaConfig;
use alpheus_sources::session::centre::Centre;
use std::path::PathBuf;

/// How many times a flush's drained answers are routed (and what that sends flushed again) before
/// the rest waits for the next read: a bound, so a chatty application cannot spin the loop.
const SETTLE_ROUNDS: usize = 8;

/// `C` is the notifications server's centre: the daemon's, or none (`NoCentre`) for a connection
/// that serves no notifications.
pub struct SessionConn<C: Centre = NoCentre> {
    bus: SessionBus,
    /// The tray's watcher, host and menu on this connection; None unless asked.
    tray: Option<Tray>,
    /// The portal's color-scheme, followed on this connection; None unless asked.
    appearance: Option<Appearance>,
    /// The MPRIS consumer; None unless asked.
    media: Option<Mpris>,
    /// The notifications server; None unless asked.
    notifications: Option<Notifications<C>>,
    /// The user manager's failed-units count; None unless asked.
    failed: Option<UserUnits>,
    /// What answers drained by a flush made happen during a call that returns no `BusOutput`
    /// (`start_*`, `*_do`, the menu's calls): merged into the next output, or taken with
    /// `take_deferred`.
    deferred: BusOutput,
}

impl<C: Centre> SessionConn<C> {
    /// No client yet: the connection alone.
    pub fn new(bus: SessionBus) -> SessionConn<C> {
        SessionConn { bus, tray: None, appearance: None, media: None, notifications: None, failed: None, deferred: BusOutput::default() }
    }

    /// The connection with the tray on it (what the tray module's startup wants).
    pub fn with_tray(bus: SessionBus, proc_root: PathBuf) -> SessionConn<C> {
        let mut conn = SessionConn::new(bus);
        conn.start_tray(proc_root);
        conn
    }

    /// The tray's watcher and host on this connection: RequestName, the NameOwnerChanged rule and
    /// the host's inventory. Once: a second call is a no-op.
    pub fn start_tray(&mut self, proc_root: PathBuf) {
        if self.tray.is_none() {
            self.tray = Some(Tray::start(&mut self.bus, proc_root));
            self.settle_deferred();
        }
    }

    /// Follows the portal's color-scheme: the match rule, then one ReadOne (pending, its 2 s
    /// deadline on the connection's timer). Once: a second call is a no-op.
    pub fn start_appearance(&mut self) {
        if self.appearance.is_none() {
            self.appearance = Some(Appearance::start(&mut self.bus));
            self.settle_deferred();
        }
    }

    /// Follows the MPRIS players: two rules, then one ListNames. Once. `view` builds the bar's view
    /// of them (the media feature's): an argument, so a caller cannot start the players and show
    /// nothing for want of it.
    pub fn start_media(&mut self, cfg: &MediaConfig, view: ViewFn) {
        if self.media.is_none() {
            self.media = Some(Mpris::start(&mut self.bus, cfg).with_view(view));
            self.settle_deferred();
        }
    }

    /// Follows the user manager's failed-units count: two match rules, then the question for the
    /// owner. Once.
    pub fn start_failed(&mut self, subscribe: bool) {
        if self.failed.is_none() {
            self.failed = Some(UserUnits::start(&mut self.bus, subscribe));
            self.settle_deferred();
        }
    }

    /// Serves notifications: RequestName with flags 0 (queued behind another server, never
    /// replacing it). Once. The bell's first view waits in `deferred`.
    pub fn start_notifications(&mut self, center: C) {
        if self.notifications.is_none() {
            self.notifications = Some(Notifications::start(&mut self.bus, center));
            let mut out = self.settled();
            out.merge(self.notifications_output(false));
            self.deferred.merge(out);
        }
    }

    pub fn tray(&self) -> Option<&Tray> {
        self.tray.as_ref()
    }

    pub fn media(&self) -> Option<&Mpris> {
        self.media.as_ref()
    }

    pub fn notifications(&self) -> Option<&Notifications<C>> {
        self.notifications.as_ref()
    }

    pub fn failed(&self) -> Option<&UserUnits> {
        self.failed.as_ref()
    }

    pub fn portal(&self) -> Option<Mode> {
        self.appearance.as_ref().and_then(Appearance::portal)
    }

    pub fn follows_portal(&self) -> bool {
        self.appearance.is_some()
    }

    /// Runs `f` on the user manager's count with this connection (the system count was just read,
    /// a `failed-refresh`): flushed, and what the flush drained kept for `take_deferred`, never
    /// routed re-entrantly.
    pub fn failed_do(&mut self, f: impl FnOnce(&mut UserUnits, &mut SessionBus)) {
        if let Some(failed) = self.failed.as_mut() {
            f(failed, &mut self.bus);
            self.settle_deferred();
        }
    }

    /// Runs `f` on the media consumer with this connection (a control, the popup's Seeked rule and
    /// position reads, a pin): flushed, kept as `failed_do` does (`App::mpris_do` is its one
    /// caller).
    pub fn media_do(&mut self, f: impl FnOnce(&mut Mpris, &mut SessionBus)) {
        if let Some(media) = self.media.as_mut() {
            f(media, &mut self.bus);
            self.settle_deferred();
        }
    }

    /// Runs `f` on the notifications server (an expiry, a click, the panel, a verb): its signals
    /// sent and flushed, its view and bubbles kept for `take_deferred`, never routed re-entrantly
    /// (`BusApp::notifications_do`, under `NotifyService`, is its one caller).
    pub fn notifications_do(&mut self, f: impl FnOnce(&mut Notifications<C>)) {
        if let Some(n) = self.notifications.as_mut() {
            f(n);
            for m in n.take_effects() {
                self.bus.send_message(m);
            }
            let mut out = self.settled();
            out.merge(self.notifications_output(false));
            self.deferred.merge(out);
        }
    }
}
