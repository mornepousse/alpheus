//! The failed-units module's pure half: the total of the two managers' counts, and the notice's rule.
//!
//! Never: read a bus, a file or a clock, or start anything; it only works on the counts it is handed.
//! See: docs/features/failed.md, docs/decisions.md ("A source that is down is not a state", "The
//!   failed-units notice waits for both managers")

use crate::features::notify::FAILED_TAG;
use crate::features::notify::{Incoming, Urgency, action};
use crate::state::Failed;
use alpheus_config::config::{BarConfig, ModuleId};

/// The system count plus the user count, each when known; None when neither is known.
///
/// A count never known is left out of the sum, and nothing is drawn while neither has ever been
/// known. See docs/decisions.md,
/// "A source that is down is not a state".
pub fn total(f: &Failed) -> Option<u32> {
    match (f.system, f.user) {
        (None, None) => None,
        // `saturating_add` stops at the largest `u32` instead of wrapping round.
        (system, user) => Some(system.unwrap_or(0).saturating_add(user.unwrap_or(0))),
    }
}

/// When to send `[failed] notify`'s notice: once when the total rises above the last total
/// notified; a total of 0 re-arms it. Like the battery alerts, a notice counts as given only while
/// the server is serving, and the latest total is kept to be offered again when it starts.
///
/// See docs/decisions.md, "The failed-units notice waits for both managers".
#[derive(Debug, Default)]
pub struct Notice {
    /// The highest total a notice was sent for since the total was last 0.
    notified: u32,
    /// The latest total seen, to be offered again when the server starts.
    last: Option<u32>,
    /// The system manager has answered once (an unknown count included: the bus down or no owner
    /// also publishes `Units(None)`). The notice exists only with the module, which wants the
    /// domain, so an answer always comes.
    system_seen: bool,
    /// The user manager has answered once (or will never: no session bus, `user_units = false`).
    /// Before both have, the total is half of what it will be, and the first notice would carry it.
    user_seen: bool,
}

/// What the notice answered: a bubble for the service, or nothing.
#[must_use]
#[derive(Debug)]
pub(crate) enum Out {
    Nothing,
    Notice(Box<Incoming>),
}

impl Notice {
    /// The notice's turn after a total: `again` offers the last total seen once more (the server
    /// just started), else `total` is the bar's. A notice when the total rose above the last one
    /// notified and `serving`; the log line is fixed words.
    pub(crate) fn deliver(&mut self, again: bool, total: Option<u32>, serving: bool) -> Out {
        let total = if again { self.last } else { total };
        let Some(n) = self.feed(total, serving) else { return Out::Nothing };
        alpheus_base::log::write("failed: notice");
        Out::Notice(Box::new(incoming(n)))
    }

    /// The system manager answered.
    pub fn settle_system(&mut self) {
        self.system_seen = true;
    }

    /// The user manager answered (or no client will ask it).
    pub fn settle_user(&mut self) {
        self.user_seen = true;
    }

    /// The latest total seen.
    pub fn last(&self) -> Option<u32> {
        self.last
    }

    /// Gives the notice a total. None means the total is unknown and nothing changes; `Some(n)` in
    /// the answer means: send the notice for `n` units.
    pub fn feed(&mut self, total: Option<u32>, serving: bool) -> Option<u32> {
        // `?` after a value that may be None ends the function with None: no total, nothing to do.
        let n = total?;
        self.last = Some(n);
        // Wait for both managers: see the type's comment.
        if !(self.system_seen && self.user_seen) {
            return None;
        }
        // A total of 0 re-arms the notice.
        if n == 0 {
            self.notified = 0;
            return None;
        }
        // Not serving: nothing is marked as notified, so the notice stays armed.
        if n > self.notified && serving {
            self.notified = n;
            return Some(n);
        }
        None
    }
}

/// The notice runs only with `[failed] notify` on and both the `failed` and `notifications`
/// modules in `modules`.
pub fn notice_wanted(c: &BarConfig) -> bool {
    c.failed.notify && c.modules.contains(&ModuleId::Failed) && c.modules.contains(&ModuleId::Notifications)
}

/// The notification for `n` failed units: "N units failed" ("1 unit failed" for one), pointing at
/// the Diagnostics tab: its `default` action, a click on the notice, opens it (`bubbles::click_action`). Normal
/// urgency and the server's default timeout (`expire_ms` of -1).
pub fn incoming(n: u32) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: if n == 1 { "1 unit failed".to_string() } else { format!("{n} units failed") },
        body: "Click to open Diagnostics".into(),
        actions: action("default", "Open").into_iter().collect(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: Some(FAILED_TAG.into()),
    }
}

pub mod app;
pub(crate) use app::UserUnits;

#[cfg(test)]
mod tests;

/// Where the user manager's count starts, from what the session bus host says: true when its client
/// is to be started on the bus (opened or joined); a missing bus is said once in a fixed word.
pub(crate) fn start_plan(host: crate::session_bus::hosting::Host) -> bool {
    use crate::session_bus::hosting::Host;
    match host {
        Host::Nothing => false,
        Host::NoBus => {
            alpheus_base::log::write("failed: no session bus");
            false
        }
        Host::OnBus | Host::OwnBus => true,
    }
}
