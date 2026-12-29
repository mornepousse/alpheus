//! The notification server's model: what a client sent, cleaned and capped, and which of it shows.
//!
//! Never:
//! - name D-Bus, or start anything (a thread, a process, a timer);
//! - read the clock: the callers pass `now` (an `Instant`) and `at` (the local time in minutes,
//!   `clock::local_minutes`);
//! - write a log line (a guardrail, `the_notification_rules_log_nothing`, reads this file);
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`);
//! - hold more than `history + MAX_LIVE` entries, each field capped.
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("A bubble's timeout follows its urgency", "A bubble is given by guards in a
//! fixed order, and a critical one always shows", "A bubble's timeout starts when it first shows",
//! "An identical notification within one second is merged, unless it would add a bubble", "A
//! notification's text is cleaned in one linear pass", "An unknown `replaces_id` is accepted as
//! that id", "A rule is matched on the whole app name, any case").

use crate::notify::{effect::Effect, entry::Entry, timeouts::Timeouts};
use alpheus_config::notify::{
    notifications_config::NotificationsConfig, notify_rule::NotifyRule, rule_action::RuleAction, rule_urgency::RuleUrgency,
};
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::notify::urgency::Urgency;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

mod closing;
mod flood;
mod intake;
mod queue;
mod served;
mod settings;

/// An identical notification arriving within this long of the last one is merged into it; the
/// window slides with each merge.
pub const MERGE_WINDOW: Duration = Duration::from_secs(1);

/// Each identity's token bucket: this many bubbles at once, then one more per whole second.
pub const BUCKET: u32 = 10;

/// Live notifications at most (bubbles shown or waiting): beyond, history only; a critical one
/// makes room (the oldest normal bubble goes).
pub const MAX_LIVE: usize = 32;

/// Identities with a bucket at most; a full bucket is forgotten.
pub const MAX_BUCKETS: usize = 64;

/// An entry and what only the model needs about it (the `Entry` is what the bubbles and the panel
/// get to see).
#[derive(Debug, Clone)]
struct Slot {
    entry: Entry,
    tag: Option<String>,
    /// When it last arrived (the merge window slides).
    arrived: Instant,
    /// How long its bubble stays once shown: Some only while live with a finite timeout.
    life: Option<Duration>,
    /// When its bubble expires: armed (`Center::arm`) the first time it is among the bubbles that
    /// show, do-not-disturb aside; None while it waits beyond `max_visible`, and for a sticky one.
    expiry: Option<Instant>,
    /// The host drew it with its timer running (`Center::seen`): pushed back behind newer bubbles,
    /// it keeps its expiry.
    shown: bool,
    /// In the history (not transient, and within the cap).
    kept: bool,
    /// One of alpheus's own notices (battery, power-off warning, portal...), out of any bus peer's reach.
    own: bool,
    /// The sender gave an app name (else only its desktop entry names it: `Center::apps`).
    named: bool,
}

#[derive(Debug, Clone)]
struct Bucket {
    identity: String,
    tokens: u32,
    since: Instant,
}

impl Bucket {
    /// The tokens it holds at `now`: one more per whole second since `since`, up to BUCKET.
    /// `saturating_add` stops at the largest number instead of wrapping round.
    fn tokens_at(&self, now: Instant) -> u32 {
        let secs = now.saturating_duration_since(self.since).as_secs();
        self.tokens.saturating_add(u32::try_from(secs).unwrap_or(u32::MAX)).min(BUCKET)
    }

    /// Refilled to `now`; a full bucket restarts its clock.
    fn refill(&mut self, now: Instant) {
        let secs = now.saturating_duration_since(self.since).as_secs();
        if secs == 0 {
            return;
        }
        self.tokens = self.tokens_at(now);
        self.since = if self.tokens == BUCKET { now } else { self.since + Duration::from_secs(secs) };
    }

    /// Spends one token (after a refill) and says whether there was one.
    fn take(&mut self, now: Instant) -> bool {
        self.refill(now);
        let some = self.tokens > 0;
        if some {
            self.tokens -= 1;
        }
        some
    }
}

/// A `[[notifications.rules]]` entry as the center keeps it: the app lowercased once.
#[derive(Debug, Clone)]
struct Rule {
    app: String,
    action: Option<RuleAction>,
    urgency: Option<Urgency>,
}

impl Rule {
    fn of(r: &NotifyRule) -> Rule {
        let urgency = r.urgency.map(|u| match u {
            RuleUrgency::Low => Urgency::Low,
            RuleUrgency::Normal => Urgency::Normal,
            RuleUrgency::Critical => Urgency::Critical,
        });
        Rule { app: r.app.to_lowercase(), action: r.action, urgency }
    }
}

/// The notifications: the history, the live bubbles and their expiries, the id counter, the tags,
/// the buckets, do-not-disturb, the unread count.
#[derive(Debug, Clone)]
pub struct Center {
    /// Newest first.
    slots: VecDeque<Slot>,
    next_id: u32,
    buckets: Vec<Bucket>,
    dnd: bool,
    timeouts: Timeouts,
    max_visible: usize,
    history: usize,
    /// What `notify` itself closed (a critical demoted), for the D-Bus side (`take_effects`).
    effects: Vec<Effect>,
    /// `[[notifications.rules]]`, first match wins.
    rules: Vec<Rule>,
}

impl Center {
    pub fn new(cfg: &NotificationsConfig, dnd: bool) -> Center {
        Center {
            slots: VecDeque::new(),
            next_id: 1,
            buckets: Vec::new(),
            dnd,
            timeouts: Timeouts::of(cfg),
            max_visible: usize::from(cfg.max_visible),
            history: usize::from(cfg.history),
            effects: Vec::new(),
            rules: cfg.rules.iter().map(Rule::of).collect(),
        }
    }

    /// The synchronous tag notification `id` arrived with, while it is kept.
    pub fn tag(&self, id: u32) -> Option<&str> {
        self.slots.iter().find(|s| s.entry.id == id)?.tag.as_deref()
    }

    fn position(&self, id: u32) -> Option<usize> {
        self.slots.iter().position(|s| s.entry.id == id)
    }

    fn live_count(&self) -> usize {
        self.slots.iter().filter(|s| s.entry.live).count()
    }

    /// Entries beyond the history cap leave it (newest kept); entries neither kept nor live go.
    fn trim(&mut self) {
        let cap = self.history;
        let mut kept = 0;
        for s in &mut self.slots {
            if s.kept {
                kept += 1;
                s.kept = kept <= cap;
            }
        }
        self.slots.retain(|s| s.kept || s.entry.live);
    }

    /// Whether `id` is an entry a bus peer sent (alpheus's own notices are not).
    pub fn sent_by_peer(&self, id: u32) -> bool {
        self.position(id).is_some_and(|i| !self.slots[i].own)
    }

    /// Whether `id` is one of alpheus's own notices.
    pub fn is_own(&self, id: u32) -> bool {
        self.position(id).is_some_and(|i| self.slots[i].own)
    }

    /// The history, newest first.
    pub fn history(&self) -> impl Iterator<Item = &Entry> {
        self.slots.iter().filter(|s| s.kept).map(|s| &s.entry)
    }

    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.position(id).map(|i| &self.slots[i].entry)
    }

    /// Opening the panel: everything read.
    pub fn mark_read(&mut self) {
        for s in &mut self.slots {
            s.entry.read = true;
        }
    }

    pub fn set_dnd(&mut self, on: bool) {
        self.dnd = on;
    }

    pub fn dnd(&self) -> bool {
        self.dnd
    }

    /// The bell: unread entries of the history, do-not-disturb, and whether the name is ours.
    pub fn view(&self, serving: bool) -> NotifyView {
        let unread = self.slots.iter().filter(|s| s.kept && !s.entry.read).count();
        // `try_from` fails only above `u16::MAX`, which the history (200 entries at most) cannot
        // reach; the count would then saturate.
        NotifyView { unread: u16::try_from(unread).unwrap_or(u16::MAX), dnd: self.dnd, serving }
    }
}

#[cfg(test)]
mod tests;
