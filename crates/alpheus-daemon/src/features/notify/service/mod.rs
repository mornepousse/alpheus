//! The notification service: the one door a bubble goes through, and the facts around it.
//!
//! A feature never reaches the server: it returns a notice (`Out::Notice`) or, while it is not a
//! leaf yet, the root calls `post`. A change made on the bar's side (a click, an expiry,
//! do-not-disturb, Clear all) goes through `act`. Both set `changed`; the root reads it once per
//! pass (`App::notify_refresh`) and syncs the bubbles and the panel once, however many notices the
//! pass posted. The server itself stays in `SessionConn`, which answers the bus; this service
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

#[derive(Debug, Default)]
pub(crate) struct NotifyService {
    /// Something the bubbles or the panel show may have moved since the last `take_changed`.
    changed: bool,
    /// The live notice of each owner.
    owned: Vec<(u32, NoticeOwner)>,
}

impl NotifyService {
    pub(crate) fn new() -> NotifyService {
        NotifyService { changed: false, owned: Vec::with_capacity(OWNED) }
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
        self.changed = true;
    }

    /// Whether the bubbles and the panel must be synced, once: read by the root's pass.
    pub(crate) fn take_changed(&mut self) -> bool {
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

#[cfg(test)]
mod tests;
