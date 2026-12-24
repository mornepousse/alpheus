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

use crate::codec;
use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::conn::bus_output::BusOutput;
use crate::follow::appearance::Appearance;
use crate::follow::mpris::Mpris;
use crate::follow::mpris::view_fn::ViewFn;
use crate::follow::user_units::UserUnits;
use crate::notify::no_centre::NoCentre;
use crate::notify::notifications;
use crate::notify::notifications::Notifications;
use crate::tray::items::Item;
use crate::tray::menu_session::MenuSession;
use crate::tray::role::Role;
use crate::tray::router::Tray;
use crate::wire::Message;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::incoming::Incoming;
use crate::wire::messages::refusal;
use crate::wire::session_bus::SessionBus;
use alpheus_common::theme::mode::Mode;
use alpheus_config::modules::media_config::MediaConfig;
use alpheus_sources::session::centre::Centre;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::item_key::ItemKey;
use std::io;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::time::Instant;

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

    /// What the bar must hear from the notifications server after a batch: its view when it
    /// changed, whether the bubbles moved. `closed`: the bus went, and the name with it.
    fn notifications_output(&mut self, closed: bool) -> BusOutput {
        let Some(n) = self.notifications.as_mut() else { return BusOutput::default() };
        if closed {
            n.lost();
        }
        BusOutput { notifications: n.take_change(), bubbles: n.take_bubbles_change(), ..BusOutput::default() }
    }

    pub fn watch_fd(&mut self) -> io::Result<OwnedFd> {
        self.bus.watch_fd()
    }

    /// The fd is readable: everything queued is routed, then flushed.
    pub fn on_readable(&mut self) -> BusOutput {
        let incoming = self.bus.read();
        self.route(incoming)
    }

    /// The deadline timer fired (`now` is the instant calloop scheduled, possibly earlier than the
    /// real time): what already arrived is read first, so an answer waiting in the queue is never
    /// reported as a timeout; then the calls due by the real time are answered with Timeout, a
    /// burst of them costing one wake-up, and routed.
    pub fn on_deadline(&mut self, now: Instant) -> BusOutput {
        let mut incoming = self.bus.read();
        incoming.extend(self.bus.expire(Instant::now().max(now)));
        self.route(incoming)
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.bus.next_deadline()
    }

    pub fn pending(&self) -> usize {
        self.bus.pending()
    }

    /// Answers a flush drained that no routing has taken yet: after a burst past `SETTLE_ROUNDS`
    /// they wait with no fd event to announce them (`App::bus_sync` routes them from an idle).
    pub fn has_ready(&self) -> bool {
        self.bus.has_ready()
    }

    /// Whether a flush drained answers that no caller has routed yet (`take_deferred`).
    pub fn has_deferred(&self) -> bool {
        self.deferred != BusOutput::default()
    }

    pub fn take_deferred(&mut self) -> BusOutput {
        std::mem::take(&mut self.deferred)
    }

    fn settle_deferred(&mut self) {
        let out = self.settled();
        self.deferred.merge(out);
    }

    /// Flushes, routes what the flush drained (bounded), and returns it with anything deferred.
    fn settled(&mut self) -> BusOutput {
        let mut out = std::mem::take(&mut self.deferred);
        out.merge(self.settle());
        out
    }

    /// Flush, then route the answers the flush read into libdbus's queue (the fd no longer reads as
    /// ready for them), flushing again what that sends, `SETTLE_ROUNDS` times at most.
    fn settle(&mut self) -> BusOutput {
        let mut out = BusOutput::default();
        for _ in 0..SETTLE_ROUNDS {
            self.bus.flush();
            if !self.bus.has_ready() {
                return out;
            }
            let ready = self.bus.take_ready();
            out.merge(self.dispatch(ready));
        }
        self.bus.flush();
        out
    }

    /// Routes `incoming`, then flushes and routes what the flush drained.
    fn route(&mut self, incoming: Vec<Incoming>) -> BusOutput {
        let mut out = std::mem::take(&mut self.deferred);
        out.merge(self.dispatch(incoming));
        out.merge(self.settle());
        out
    }

    /// Routes `incoming` to its owners; sends what that makes, flushing nothing.
    fn dispatch(&mut self, incoming: Vec<Incoming>) -> BusOutput {
        let mut out = BusOutput::default();
        for i in incoming {
            match i {
                Incoming::Answer { id, call, result } => {
                    let result = result.and_then(|m| codec::reply::reply(&call, &m));
                    out.merge(self.answer(id, result));
                }
                Incoming::Signal(m) => out.merge(self.signal(&m)),
                Incoming::MethodCall(m) => self.inbound_call(m),
                Incoming::Closed => {
                    out.redraw |= self.tray.as_mut().is_some_and(Tray::closed);
                    out.bus_closed = true;
                }
            }
        }
        if let Some(tray) = self.tray.as_mut() {
            out.merge(tray.batch_end(&mut self.bus));
        }
        // The media module's text: once per batch, only when what the bar shows changed; the bus
        // gone, the module goes with it.
        if let Some(m) = self.media.as_mut() {
            if out.bus_closed {
                out.media = Some(None);
            } else if let Some(view) = m.take_view_change() {
                out.media = Some(view);
            }
        }
        // The user manager's count: once per batch, when it changed; the bus gone, it is unknown.
        if let Some(f) = self.failed.as_mut() {
            if out.bus_closed {
                f.lost();
            }
            if let Some(count) = f.take_change() {
                out.user_units = Some(count);
            }
        }
        // The notifications server: once per batch, its view and bubbles when they changed; the
        // bus gone, the name goes with it (no bubble, no timer).
        let closed = out.bus_closed;
        out.merge(self.notifications_output(closed));
        out
    }

    fn answer(&mut self, id: CallId, result: Result<Reply, CallError>) -> BusOutput {
        if let Some(n) = self.notifications.as_mut().filter(|n| n.owns(id)) {
            n.answer(id, result);
            return BusOutput::default();
        }
        if let Some(a) = self.appearance.as_mut().filter(|a| a.owns(id)) {
            return BusOutput { appearance: a.answer(id, result), ..BusOutput::default() };
        }
        if let Some(f) = self.failed.as_mut().filter(|f| f.owns(id)) {
            f.answer(&mut self.bus, id, result);
            return BusOutput::default();
        }
        if let Some(m) = self.media.as_mut().filter(|m| m.owns(id)) {
            m.answer(&mut self.bus, id, result);
            return BusOutput::default();
        }
        match self.tray.as_mut() {
            Some(tray) => tray.answer(&mut self.bus, id, result),
            None => BusOutput::default(),
        }
    }

    fn signal(&mut self, m: &Message) -> BusOutput {
        let s = codec::signal::signal(m);
        if let Signal::ColorScheme(value) = &s {
            return BusOutput { appearance: self.appearance.as_mut().and_then(|a| a.changed(*value)), ..BusOutput::default() };
        }
        // NameAcquired / NameLost for org.freedesktop.Notifications; MPRIS names, Player properties
        // and Seeked; the user manager's: theirs, never the tray's.
        if self.notifications.as_mut().is_some_and(|n| n.signal(&s)) {
            return BusOutput::default();
        }
        if let Some(media) = self.media.as_mut()
            && media.signal(&mut self.bus, &s)
        {
            return BusOutput::default();
        }
        if let Some(failed) = self.failed.as_mut()
            && failed.signal(&mut self.bus, &s)
        {
            return BusOutput::default();
        }
        let sender = m.sender().map(|s| s.to_string()).unwrap_or_default();
        match self.tray.as_mut() {
            Some(tray) => tray.signal(&mut self.bus, &s, &sender),
            None => BusOutput::default(),
        }
    }

    /// The Notifications path is served while the name is held (and refused otherwise, as is any
    /// path we do not serve: the module off, no tray); its signals (NotificationClosed for a
    /// CloseNotification) leave right after the reply. Anything else goes to the tray's watcher,
    /// or is refused: never left unanswered.
    fn inbound_call(&mut self, m: Message) {
        if notifications::serves(&m) {
            let reply = match self.notifications.as_mut() {
                Some(n) => n.handle(&m, Instant::now(), notifications::minute_now),
                None => (!m.get_no_reply()).then(|| refusal(&m)),
            };
            if let Some(r) = reply {
                self.bus.send_message(r);
            }
            if let Some(n) = self.notifications.as_mut() {
                for s in n.take_effects() {
                    self.bus.send_message(s);
                }
            }
            return;
        }
        match self.tray.as_mut() {
            Some(tray) => tray.inbound_call(&mut self.bus, m),
            None => {
                if !m.get_no_reply() {
                    self.bus.send_message(refusal(&m));
                }
            }
        }
    }

    // The tray's side, as the wiring uses it.

    pub fn items(&self) -> &[Item] {
        self.tray.as_ref().map_or(&[], Tray::items)
    }

    pub fn item(&self, key: &ItemKey) -> Option<&Item> {
        self.tray.as_ref().and_then(|t| t.item(key))
    }

    pub fn role(&self) -> Option<&Role> {
        self.tray.as_ref().map(Tray::role)
    }

    pub fn menu(&self) -> Option<&MenuSession> {
        self.tray.as_ref().and_then(Tray::menu)
    }

    /// Something of the tray is dirty (an item's property, the open menu's layout): the wiring
    /// asks for one frame.
    pub fn wants_frame(&self) -> bool {
        self.tray.as_ref().is_some_and(Tray::wants_frame)
    }

    /// A frame callback: the host's dirty properties re-read.
    pub fn on_frame(&mut self) -> BusOutput {
        if let Some(tray) = self.tray.as_mut() {
            tray.on_frame(&mut self.bus);
        }
        self.settled()
    }

    /// Runs the gesture; `open_menu` at once or when Activate's answer is an error reply. The
    /// calls leave at once (flushed).
    pub fn gesture(&mut self, key: &ItemKey, g: Gesture, at: (i32, i32)) -> BusOutput {
        let mut out = match self.tray.as_mut() {
            Some(tray) => tray.gesture(&mut self.bus, key, g, at),
            None => BusOutput::default(),
        };
        out.merge(self.settled());
        out
    }

    /// Opens `key`'s menu (one at a time); false when the item is gone or has no Menu.
    pub fn open_menu(&mut self, key: &ItemKey) -> bool {
        let opened = self.tray.as_mut().is_some_and(|t| t.open_menu(&mut self.bus, key));
        if opened {
            self.settle_deferred();
        }
        opened
    }

    pub fn menu_submenu(&mut self, id: i32) {
        if self.tray.as_mut().is_some_and(|t| t.menu_submenu(&mut self.bus, id)) {
            self.settle_deferred();
        }
    }

    pub fn menu_click(&mut self, id: i32, timestamp: u32) {
        if self.tray.as_mut().is_some_and(|t| t.menu_click(&mut self.bus, id, timestamp)) {
            self.settle_deferred();
        }
    }

    pub fn close_menu(&mut self) {
        if self.tray.as_mut().is_some_and(|t| t.close_menu(&mut self.bus)) {
            self.settle_deferred();
        }
    }
}
