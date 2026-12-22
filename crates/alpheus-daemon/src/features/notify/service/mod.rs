//! The notification service: the one door a bubble goes through, and the facts around it.
//!
//! A feature never reaches the server: it returns a notice (`Out::Notice`) or, while it is not a
//! leaf yet, the root calls `post`. A change made on the bar's side (a click, an expiry,
//! do-not-disturb, Clear all) goes through `act`. Both set `changed`; the root reads it once per
//! pass (`refresh`, run by the loop of `main_loop`) and syncs the bubbles and the panel once,
//! however many notices the pass posted or bus outputs it routed. The server itself stays in `SessionConn`, which answers the bus; this service
//! holds no connection and takes the `BusApp` handle as an argument, never `App`.
//!
//! Never:
//! - sync the bubbles or the panel itself (that is the root's one pass);
//! - post while the name is not held (`post` answers 0 and changes nothing);
//! - keep more than `OWNED` owners (one live notice per owner: a new one replaces the old).
//!
//! See: docs/ARCHITECTURE.md ("One session bus owner, one notification service", I9).

use crate::features::notify::Incoming;
use crate::session_bus::notifications::{Notifications, minute_now};
use crate::startup::bus::BusApp;
use std::time::Instant;

mod click;
mod types;
pub(crate) use click::NoticeClick;
pub(crate) use types::{NoticeOwner, Posting};

/// One live notice per owner, so the table never outgrows the list of owners.
const OWNED: usize = 2;

/// What a pass must sync: the bubbles, the panel, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Changed {
    pub(crate) bubbles: bool,
    pub(crate) panel: bool,
}

impl Changed {
    pub(crate) fn any(self) -> bool {
        self.bubbles || self.panel
    }
}

#[derive(Debug, Default)]
pub(crate) struct NotifyService {
    /// What the bubbles or the panel show may have moved since the last `take_changed`.
    changed: Changed,
    /// The live notice of each owner.
    owned: Vec<(u32, NoticeOwner)>,
}

impl NotifyService {
    pub(crate) fn new() -> NotifyService {
        NotifyService { changed: Changed::default(), owned: Vec::with_capacity(OWNED) }
    }

    /// Gives a notice to the server: its id, 0 when a rule dropped it or the name is not held.
    pub(crate) fn post(&mut self, bus: &mut BusApp, n: Incoming, how: Posting) -> u32 {
        let mut id = 0;
        bus.notifications_do(|s| id = self.post_on(s, n, how));
        id
    }

    /// A change on the bar's side, run on the server; its signals leave at once, its view and
    /// bubbles follow in the pass's one sync.
    pub(crate) fn act(&mut self, bus: &mut BusApp, f: impl FnOnce(&mut Notifications)) {
        bus.notifications_do(|s| self.act_on(s, f));
    }

    /// The core of `post`, on a server: nothing when the name is not held.
    pub(crate) fn post_on(&mut self, s: &mut Notifications, n: Incoming, how: Posting) -> u32 {
        if !s.held() {
            return 0;
        }
        let mut id = 0;
        self.act_on(s, |s| {
            s.act(|c| {
                let (now, at) = (Instant::now(), minute_now());
                id = if how.is_exempt() { c.notify_exempt(n, now, at) } else { c.notify(n, now, at) };
                c.take_effects()
            });
        });
        if let (Some(owner), true) = (how.owner(), id != 0) {
            self.own(id, owner);
        }
        id
    }

    /// The core of `act`, on a server.
    pub(crate) fn act_on(&mut self, s: &mut Notifications, f: impl FnOnce(&mut Notifications)) {
        f(s);
        self.changed = Changed { bubbles: true, panel: true };
    }

    /// The bus said the notification view or the bubbles moved: the pass syncs the bubbles.
    pub(crate) fn mark_bubbles(&mut self) {
        self.changed.bubbles = true;
    }

    /// A bus output arrived: the pass refreshes the panel (it reads what the output stored).
    pub(crate) fn mark_panel(&mut self) {
        self.changed.panel = true;
    }

    /// What the bubbles and the panel must sync, once: read by the root's pass, last (a panic in
    /// what the pass routes first must not lose the change).
    pub(crate) fn take_changed(&mut self) -> Changed {
        std::mem::take(&mut self.changed)
    }

    /// A click on notification `id`: its owner, when it is the live notice of one. A notice that
    /// was replaced or forgotten has no owner, so a late click does nothing.
    pub(crate) fn clicked(&self, id: u32, own: bool) -> Option<NoticeClick> {
        self.owned.iter().find(|(i, _)| *i == id).map(|&(id, owner)| NoticeClick::new(owner, id, own))
    }

    fn own(&mut self, id: u32, owner: NoticeOwner) {
        self.owned.retain(|(_, o)| *o != owner);
        self.owned.push((id, owner));
    }
}

/// The pass of a loop iteration: `route` delivers what the connection kept (it may mark more
/// changes), then, with `take_changed` read last, `sync` runs once with what is marked, however
/// many notices, acts and bus outputs the iteration held. Nothing marked, nothing synced.
pub(crate) fn refresh<S>(
    state: &mut S,
    service: impl Fn(&mut S) -> &mut NotifyService,
    route: impl FnOnce(&mut S),
    sync: impl FnOnce(&mut S, Changed),
) {
    route(state);
    let changed = service(state).take_changed();
    if changed.any() {
        sync(state, changed);
    }
}

#[cfg(test)]
mod tests;
