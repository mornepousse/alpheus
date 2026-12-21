//! The tray's state on the daemon: its connection while the session bus lives, the timer of its
//! pending calls, and the bookkeeping of the idle callbacks and the frame request that serve it.
//!
//! Never:
//! - arm the timer except while a call is pending: at rest no timer exists (`sync_deadline`);
//! - queue the same idle callback twice (`claim_deferred`, `claim_ready`);
//! - start a thread or a command (a guardrail, `the_tray_spawns_no_thread`, covers this file).
//!
//! See: docs/features/tray.md, docs/decisions.md ("A burst of tray changes is redrawn once per frame
//! callback")

use crate::deadline::DeadlineTimer;
use crate::session_bus::router::Tray;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use std::time::Instant;

/// The tray on the daemon: `None` in `conn` without the module, without a session bus, or once the
/// bus closed (never reconnected).
pub(crate) struct TrayApp {
    conn: Option<Tray>,
    /// Armed only while tray calls are pending (2 s timeouts).
    timer: DeadlineTimer,
    /// The bar surface whose frame callback was asked for the tray's dirty properties (None: none asked).
    frame_pending: Option<WlSurface>,
    /// An idle callback is queued to route what a void tray call's flush drained
    /// (`Tray::take_deferred`): `open_menu`, `menu_submenu`, `menu_click`, `close_menu` return no
    /// output, so it is routed right after the current dispatch, never re-entrantly.
    deferred_queued: bool,
    /// An idle callback is queued to route what waits in a bus's `ready` with no fd event to
    /// announce it: answers a flush drained, or that the settle rounds left after a burst.
    /// One per connection (the link's is `link.ready_queued`).
    ready_queued: bool,
}

impl TrayApp {
    pub(crate) fn new() -> TrayApp {
        TrayApp { conn: None, timer: DeadlineTimer::new(), frame_pending: None, deferred_queued: false, ready_queued: false }
    }

    pub(crate) fn conn(&self) -> Option<&Tray> {
        self.conn.as_ref()
    }

    pub(crate) fn conn_mut(&mut self) -> Option<&mut Tray> {
        self.conn.as_mut()
    }

    /// The connection comes up (startup).
    pub(crate) fn connect(&mut self, tray: Tray) {
        self.conn = Some(tray);
    }

    /// The bus closed: the tray stays empty for good.
    pub(crate) fn disconnect(&mut self) {
        self.conn = None;
    }

    /// Arms the timer at the next pending call's deadline, removes it when none is pending.
    pub(crate) fn sync_deadline<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        at: Option<Instant>,
        fire: fn(&mut D, Instant),
    ) {
        self.timer.sync_opt(handle, at, fire);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }

    /// Whether to queue the idle callback that routes the answers the tray kept: when there are
    /// some and none is queued already. True marks it queued.
    pub(crate) fn claim_deferred(&mut self, has: bool) -> bool {
        claim(&mut self.deferred_queued, has)
    }

    /// The idle callback runs: the next answers may queue another.
    pub(crate) fn deferred_done(&mut self) {
        self.deferred_queued = false;
    }

    /// Like `claim_deferred`, for the answers left waiting in `ready` with no fd event to announce them.
    pub(crate) fn claim_ready(&mut self, has: bool) -> bool {
        claim(&mut self.ready_queued, has)
    }

    pub(crate) fn ready_done(&mut self) {
        self.ready_queued = false;
    }

    /// A frame callback is asked and not yet answered.
    pub(crate) fn frame_asked(&self) -> bool {
        self.frame_pending.is_some()
    }

    pub(crate) fn ask_frame(&mut self, surface: WlSurface) {
        self.frame_pending = Some(surface);
    }

    /// The ask on `surface` is over, its frame came or its bar went: true when it was the one asked,
    /// and the ask is cleared.
    pub(crate) fn clear_frame_of(&mut self, surface: &WlSurface) -> bool {
        let ours = self.frame_pending.as_ref() == Some(surface);
        if ours {
            self.frame_pending = None;
        }
        ours
    }
}

fn claim(queued: &mut bool, has: bool) -> bool {
    let claim = has && !*queued;
    *queued |= claim;
    claim
}

#[cfg(test)]
mod tests;
