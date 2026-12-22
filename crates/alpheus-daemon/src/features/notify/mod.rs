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

use crate::grid::text_width;
use crate::icons;
use crate::session_bus::notifications::{Centre, Notifications, Wire};
use alpheus_config::config::{NotificationsConfig, NotifyRule, RuleAction, RuleUrgency};
use std::any::Any;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub use alpheus_vocab::vocab::{Action, Incoming, NotifyView, Urgency};

pub use crate::session_bus::codec::clamp::{MAX_ACTIONS, MAX_APP, MAX_BODY, MAX_HINT, MAX_KEY, MAX_LABEL, MAX_SUMMARY, RAW_MAX};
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

/// Category glyphs, checked in JetBrainsMono Nerd Font Mono 3.4.0's post table.
pub const EMAIL: char = '\u{f01ee}'; // md-email
pub const CHAT: char = '\u{f0369}'; // md-message_text
pub const NETWORK: char = '\u{f0317}'; // md-lan
pub const DEVICE: char = '\u{f0fb0}'; // md-devices
pub const DOWNLOAD: char = '\u{f01da}'; // md-download

/// One notification, as the bubbles and the panel show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    /// Bumped by each replacement: a click carries the revision it saw.
    pub revision: u32,
    /// `desktop-entry`, else the app name: keys the bucket, the merge window, the tag and the glyph.
    pub identity: String,
    /// The name shown: the app name, else the identity.
    pub app: String,
    pub glyph: char,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    pub urgency: Urgency,
    /// When it arrived, in local minutes since 1970 (`clock::local_minutes`): "14:02" today,
    /// "Oct 8" on another day.
    pub at: u32,
    /// It has a bubble (shown or waiting).
    pub live: bool,
    pub read: bool,
    pub resident: bool,
}

/// `NotificationClosed`'s reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    Closed = 3,
}

/// What the D-Bus side must emit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Closed(u32, CloseReason),
    Invoked(u32, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub default: Duration,
    pub min: Duration,
    pub max: Duration,
}

impl Timeouts {
    pub fn of(cfg: &NotificationsConfig) -> Timeouts {
        let s = |n: u32| Duration::from_secs(n.into());
        Timeouts { default: s(cfg.timeout), min: s(cfg.timeout_min), max: s(cfg.timeout_max) }
    }
}

/// How long a bubble stays: None (sticky) when critical; a negative `expire_ms` is the default, 0
/// is `max`, any other is clamped to `min..=max`. The config refuses a `min` above `max`, but this
/// function does not rely on it (`Center::new` takes any config without checking it), so it never
/// panics. See docs/decisions.md, "A bubble's timeout follows its urgency".
pub fn timeout(urgency: Urgency, expire_ms: i32, t: &Timeouts) -> Option<Duration> {
    if urgency == Urgency::Critical {
        return None;
    }
    Some(match expire_ms {
        ..0 => t.default,
        0 => t.max,
        // `.max(t.min).min(t.max)` rather than `clamp`: `clamp` panics when min is above max.
        ms => Duration::from_millis(u64::from(ms.unsigned_abs())).max(t.min).min(t.max),
    })
}

/// One bubble to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown<'a> {
    pub entry: &'a Entry,
    pub critical: bool,
}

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

/// The id after `id`: never 0 (u32::MAX wraps to 1).
fn next_after(id: u32) -> u32 {
    id.checked_add(1).unwrap_or(1)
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

    /// The first rule whose app is the whole name of the sender or its desktop entry, any case.
    fn rule_for(&self, n: &Incoming) -> Option<&Rule> {
        // With no rule, nothing is lowercased.
        if self.rules.is_empty() {
            return None;
        }
        let entry = match n.desktop_entry.as_deref() {
            Some(d) if !d.is_empty() => Some(d.to_lowercase()),
            _ => None,
        };
        let name = n.app_name.to_lowercase();
        self.rules.iter().find(|r| r.app == name || entry.as_deref() == Some(r.app.as_str()))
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

    /// A fresh id: the counter's, skipping ids still held (after a wrap); never 0.
    fn fresh_id(&mut self) -> u32 {
        loop {
            let id = self.next_id;
            self.next_id = next_after(id);
            if self.position(id).is_none() {
                return id;
            }
        }
    }

    /// An unknown `replaces_id` taken as is: the counter jumps past it, never back.
    fn reserve(&mut self, id: u32) {
        if id >= self.next_id {
            self.next_id = next_after(id);
        }
    }

    /// A token from `identity`'s bucket. A new identity gets a bucket once the full ones are
    /// forgotten and fewer than MAX_BUCKETS remain; otherwise none.
    fn take_token(&mut self, identity: &str, now: Instant) -> bool {
        let i = match self.buckets.iter().position(|b| b.identity == identity) {
            Some(i) => i,
            None => {
                self.buckets.retain_mut(|b| {
                    b.refill(now);
                    b.tokens < BUCKET
                });
                if self.buckets.len() >= MAX_BUCKETS {
                    return false;
                }
                self.buckets.push(Bucket { identity: identity.to_string(), tokens: BUCKET, since: now });
                self.buckets.len() - 1
            }
        };
        self.buckets[i].take(now)
    }

    /// Whether `take_token` would grant one, without spending it nor forgetting any bucket.
    fn has_token(&self, identity: &str, now: Instant) -> bool {
        match self.buckets.iter().find(|b| b.identity == identity) {
            Some(b) => b.tokens_at(now) > 0,
            None => self.buckets.iter().filter(|b| b.tokens_at(now) < BUCKET).count() < MAX_BUCKETS,
        }
    }

    /// Whether a new notification (replacing nothing) would get a bubble, without spending a token.
    fn would_show(&self, identity: &str, critical: bool, now: Instant) -> bool {
        critical || (!self.dnd && self.live_count() < MAX_LIVE && self.has_token(identity, now))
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

    /// Takes in one notification and returns its id: always answered, bubble or not (replacement, tags,
    /// merging, the bucket and the history: docs/decisions.md, docs/features/notifications.md).
    pub fn notify(&mut self, n: Incoming, now: Instant, at: u32) -> u32 {
        self.take_in(n, true, now, at, true)
    }

    /// `notify` for a call from the bus: it can replace (by id or tag) only what a peer sent, never one
    /// of alpheus's own notices (docs/decisions.md, "A bus peer never touches the shell's own notices").
    pub fn notify_from(&mut self, n: Incoming, now: Instant, at: u32) -> u32 {
        self.take_in(n, false, now, at, true)
    }

    /// `CloseNotification` from the bus: closes `id` unless it is one of alpheus's own notices.
    pub fn close_from(&mut self, id: u32, now: Instant) -> Vec<Effect> {
        match self.position(id) {
            Some(i) if !self.slots[i].own => self.close(id, CloseReason::Closed, now),
            _ => Vec::new(),
        }
    }

    /// Whether `id` is an entry a bus peer sent (alpheus's own notices are not).
    pub fn sent_by_peer(&self, id: u32) -> bool {
        self.position(id).is_some_and(|i| !self.slots[i].own)
    }

    /// Whether `id` is one of alpheus's own notices.
    pub fn is_own(&self, id: u32) -> bool {
        self.position(id).is_some_and(|i| self.slots[i].own)
    }

    /// `notify` with the user's rules set aside: neither a drop, a mute nor an urgency rule touches
    /// it. For the one notice that must always be seen, the scheduled shutdown's warning, as
    /// do-not-disturb never hides a critical one (docs/decisions.md, "A scheduled shutdown always
    /// warns a minute before, even when its time has passed").
    pub fn notify_exempt(&mut self, n: Incoming, now: Instant, at: u32) -> u32 {
        self.take_in(n, true, now, at, false)
    }

    fn take_in(&mut self, mut n: Incoming, own: bool, now: Instant, at: u32, ruled: bool) -> u32 {
        // The rules come first: a drop is answered and forgotten, an urgency replaces the sender's,
        // a mute leaves the bubble out of everything below (the merge included).
        let (action, urgency) = match self.rule_for(&n).filter(|_| ruled) {
            Some(r) => (r.action, r.urgency),
            None => (None, None),
        };
        if action == Some(RuleAction::Drop) {
            return if n.replaces_id != 0 { n.replaces_id } else { self.fresh_id() };
        }
        let muted = action == Some(RuleAction::Mute);
        if let Some(u) = urgency {
            n.urgency = u;
        }
        let identity = identity_of(&n);
        let critical = n.urgency == Urgency::Critical;
        let target = self.replace_target(&mut n, &identity, own);
        if let Some(id) = self.merge_into_recent(&n, &identity, target, (muted, critical, own), now, at) {
            return id;
        }
        // A live bubble replaced stays live under do-not-disturb (updated in place, its expiry
        // recomputed); it only shows once do-not-disturb is off, unless critical.
        let had_bubble = target.is_some_and(|i| self.slots[i].entry.live);
        // The guards run in this order, so that do-not-disturb and a full screen spend no token. The
        // live cap never blocks a critical one: the oldest live normal bubble makes room (both:
        // docs/decisions.md, "A bubble is given by guards in a fixed order, and a critical one always
        // shows").
        let bubble = !muted && (had_bubble || critical || (!self.dnd && self.live_count() < MAX_LIVE && self.take_token(&identity, now)));
        if critical && bubble && !had_bubble && self.live_count() >= MAX_LIVE {
            self.demote_oldest_normal();
        }
        // `remove` gives the old entry back, so its id is kept and its revision goes up by one.
        let replaced = match target {
            Some(i) => self.slots.remove(i),
            None => None,
        };
        let (id, revision) = self.claim_id(replaced, n.replaces_id);
        let glyph = glyph_for(&identity, n.category.as_deref());
        let life = if bubble { timeout(n.urgency, n.expire_ms, &self.timeouts) } else { None };
        let kept = !n.transient && self.history > 0;
        let named = !n.app_name.is_empty();
        let app = if n.app_name.is_empty() { app_label(&identity).to_string() } else { n.app_name };
        // A mute ends the bubble it replaces: the host is told, as for a demotion.
        if muted && had_bubble {
            self.effects.push(Effect::Closed(id, CloseReason::Expired));
        }
        let entry = Entry {
            id,
            revision,
            identity,
            app,
            glyph,
            summary: n.summary,
            body: n.body,
            actions: n.actions,
            urgency: n.urgency,
            at,
            live: bubble,
            read: false,
            resident: n.resident,
        };
        self.slots.push_front(Slot { entry, tag: n.tag, arrived: now, life, expiry: None, shown: false, kept, own, named });
        if critical && bubble {
            self.demote_criticals();
        }
        self.trim();
        self.arm(now);
        id
    }

    /// The slot `n` replaces: by `replaces_id`, else by synchronous tag, among the entries of its own side (the shell's or the bus's).
    /// An id held by the other side is unknown to it: `replaces_id` is zeroed, a fresh id follows.
    fn replace_target(&self, n: &mut Incoming, identity: &str, own: bool) -> Option<usize> {
        if n.replaces_id != 0 && self.position(n.replaces_id).is_some_and(|i| self.slots[i].own != own) {
            n.replaces_id = 0;
        }
        if n.replaces_id != 0 {
            return self.position(n.replaces_id);
        }
        let tag = n.tag.as_deref()?;
        self.slots.iter().position(|s| s.tag.as_deref() == Some(tag) && s.entry.identity == identity && s.own == own)
    }

    /// Folds a repeat of a recent bubble into it: the id it got, or `None` when this one is its own.
    fn merge_into_recent(
        &mut self,
        n: &Incoming,
        identity: &str,
        target: Option<usize>,
        (muted, critical, own): (bool, bool, bool),
        now: Instant,
        at: u32,
    ) -> Option<u32> {
        // A merge never swallows a higher urgency, nor a bubble the first one never got (do-not-
        // disturb, the bucket) while this one would. The condition below is a chain: every line
        // must hold, and `let Some(i) = ...` in the middle names the entry this one merges into,
        // for the lines after it and for the body.
        if n.replaces_id == 0
            && target.is_none()
            && let Some(i) = self.slots.iter().position(|s| {
                s.own == own
                    && s.entry.identity == identity
                    && s.entry.summary == n.summary
                    && s.entry.body == n.body
                    && s.entry.urgency == n.urgency
                    && now.saturating_duration_since(s.arrived) < MERGE_WINDOW
            })
            && (self.slots[i].entry.live || muted || !self.would_show(identity, critical, now))
        {
            self.slots[i].arrived = now;
            let id = self.slots[i].entry.id;
            // A live bubble still waiting beyond `max_visible` comes to the top, as a fresh one would,
            // with the copy's time: the history stays newest first, its times in order.
            let waiting = self.shows(&self.slots[i]) && !self.bubbles().iter().any(|b| b.entry.id == id);
            if waiting && let Some(mut slot) = self.slots.remove(i) {
                slot.entry.at = at;
                self.slots.push_front(slot);
            }
            self.arm(now);
            Some(id)
        } else {
            None
        }
    }

    /// The id and revision of a stored bubble: the replaced one's, one revision up, or a fresh one.
    fn claim_id(&mut self, replaced: Option<Slot>, replaces_id: u32) -> (u32, u32) {
        match replaced {
            Some(old) => (old.entry.id, old.entry.revision.wrapping_add(1)),
            None if replaces_id != 0 => {
                self.reserve(replaces_id);
                (replaces_id, 1)
            }
            None => (self.fresh_id(), 1),
        }
    }

    /// The oldest live bubble that is not critical goes to the history, closed as expired (the live
    /// cap reached by a critical one; criticals are at most `max_visible` × 2 ≤ 16 of the 32).
    fn demote_oldest_normal(&mut self) {
        if let Some(s) = self.slots.iter_mut().rev().find(|s| s.entry.live && s.entry.urgency != Urgency::Critical) {
            s.entry.live = false;
            s.expiry = None;
            self.effects.push(Effect::Closed(s.entry.id, CloseReason::Expired));
        }
    }

    /// Live criticals beyond `max_visible` × 2 (a flood never blocks a real one): the oldest go to
    /// the history, closed as expired.
    fn demote_criticals(&mut self) {
        let cap = self.max_visible.saturating_mul(2);
        let mut seen = 0;
        for s in &mut self.slots {
            if s.entry.live && s.entry.urgency == Urgency::Critical {
                seen += 1;
                if seen > cap {
                    s.entry.live = false;
                    s.expiry = None;
                    self.effects.push(Effect::Closed(s.entry.id, CloseReason::Expired));
                }
            }
        }
    }

    /// Live slots in the order the bubbles show, do-not-disturb aside: the critical ones first,
    /// then the others, newest first within each.
    fn queue(&self) -> impl Iterator<Item = &Slot> {
        let live = |critical: bool| self.slots.iter().filter(move |s| s.entry.live && (s.entry.urgency == Urgency::Critical) == critical);
        live(true).chain(live(false))
    }

    /// The expiries after a change to the bubbles, from `now` (extras wait; docs/decisions.md,
    /// "A bubble's timeout starts when it first shows"): each bubble
    /// that shows, do-not-disturb aside (a bubble it hides keeps its timer), is armed when it has no
    /// expiry yet. One pushed back beyond `max_visible` before the host drew it (`seen`: six at
    /// once in one batch) waits again, disarmed, and gets its whole timeout when it shows; one the
    /// host drew keeps its expiry, so a steady flow never stops the bubbles from expiring.
    fn arm(&mut self, now: Instant) {
        let mut room = self.max_visible;
        for critical in [true, false] {
            for s in self.slots.iter_mut().filter(|s| s.entry.live && (s.entry.urgency == Urgency::Critical) == critical) {
                if room == 0 {
                    if !s.shown {
                        s.expiry = None;
                    }
                } else {
                    room -= 1;
                    if s.expiry.is_none() {
                        // `checked_add` gives None instead of overflowing an `Instant`.
                        s.expiry = match s.life {
                            Some(d) => now.checked_add(d),
                            None => None,
                        };
                    }
                }
            }
        }
    }

    /// The host drew the bubbles (`Notifications::take_bubbles_change`, after each batch of calls
    /// and each act): every bubble whose timer runs has shown and keeps it from now on.
    pub fn seen(&mut self) {
        for s in &mut self.slots {
            s.shown |= s.expiry.is_some();
        }
    }

    /// Ends `id`'s bubble: `Closed(id, reason)` when it was live. `Dismissed` marks it read;
    /// `Closed` (the app's call) removes it from the history too; a transient one goes.
    pub fn close(&mut self, id: u32, reason: CloseReason, now: Instant) -> Vec<Effect> {
        let Some(i) = self.position(id) else { return Vec::new() };
        let s = &mut self.slots[i];
        // `replace` sets `live` to false and gives back what it was.
        let was_live = std::mem::replace(&mut s.entry.live, false);
        s.expiry = None;
        if reason == CloseReason::Dismissed {
            s.entry.read = true;
        }
        if reason == CloseReason::Closed || !s.kept {
            self.slots.remove(i);
        }
        self.arm(now);
        if was_live { vec![Effect::Closed(id, reason)] } else { Vec::new() }
    }

    /// Runs `key` on `id`: only live, at its current `revision`, with a key it offered (a stale
    /// revision or anything else: nothing). A resident entry stays (read); any other is removed and
    /// closed as dismissed.
    pub fn invoke(&mut self, id: u32, revision: u32, key: &str, now: Instant) -> Vec<Effect> {
        let Some(i) = self.position(id) else { return Vec::new() };
        let e = &mut self.slots[i].entry;
        if !e.live || e.revision != revision || !e.actions.iter().any(|a| a.key == key) {
            return Vec::new();
        }
        let mut out = vec![Effect::Invoked(id, key.to_string())];
        if e.resident {
            e.read = true;
        } else {
            self.slots.remove(i);
            out.push(Effect::Closed(id, CloseReason::Dismissed));
            self.arm(now);
        }
        out
    }

    /// Every bubble whose time is up at `now`: `Closed(id, Expired)`; its entry stays in the history.
    pub fn expire(&mut self, now: Instant) -> Vec<Effect> {
        let mut out = Vec::new();
        for s in &mut self.slots {
            if s.expiry.is_some_and(|at| at <= now) {
                s.expiry = None;
                s.entry.live = false;
                out.push(Effect::Closed(s.entry.id, CloseReason::Expired));
            }
        }
        self.slots.retain(|s| s.kept || s.entry.live);
        self.arm(now);
        out
    }

    /// What `notify` closed on its own (a critical demoted by a flood), taken.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// The earliest expiry over the live notifications; None at rest or with sticky ones only.
    pub fn next_expiry(&self) -> Option<Instant> {
        self.slots.iter().filter_map(|s| s.expiry).min()
    }

    /// Whether `s` is a bubble `bubbles` may draw: live, and critical under do-not-disturb.
    fn shows(&self, s: &Slot) -> bool {
        s.entry.live && (!self.dnd || s.entry.urgency == Urgency::Critical)
    }

    /// The bubbles to draw: live, critical first, newest first within each, at most `max_visible`;
    /// under do-not-disturb, critical only.
    pub fn bubbles(&self) -> Vec<Shown<'_>> {
        self.queue()
            .filter(|s| self.shows(s))
            .take(self.max_visible)
            .map(|s| Shown { entry: &s.entry, critical: s.entry.urgency == Urgency::Critical })
            .collect()
    }

    /// The history, newest first.
    pub fn history(&self) -> impl Iterator<Item = &Entry> {
        self.slots.iter().filter(|s| s.kept).map(|s| &s.entry)
    }

    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.position(id).map(|i| &self.slots[i].entry)
    }

    /// Out of the history (the panel's Delete); a bubble it still has stays until it closes.
    pub fn remove(&mut self, id: u32) {
        if let Some(i) = self.position(id) {
            self.slots[i].kept = false;
            self.slots.retain(|s| s.kept || s.entry.live);
        }
    }

    /// The server stopped serving (NameLost, or the session bus gone): every
    /// bubble goes at once, with no NotificationClosed (nobody listens to us any more), and the
    /// history stays for the panel. Nothing is left to expire: `next_expiry` is None.
    pub fn hide_all(&mut self) {
        for s in &mut self.slots {
            s.entry.live = false;
            s.expiry = None;
        }
        self.slots.retain(|s| s.kept);
    }

    /// Everything gone ("Clear all"): each live bubble closed as dismissed.
    pub fn clear(&mut self) -> Vec<Effect> {
        let out = self.slots.iter().filter(|s| s.entry.live).map(|s| Effect::Closed(s.entry.id, CloseReason::Dismissed)).collect();
        self.slots.clear();
        out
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

/// What the wire says of an effect of the centre.
fn wire(effects: Vec<Effect>) -> Vec<Wire> {
    effects
        .into_iter()
        .map(|e| match e {
            Effect::Closed(id, reason) => Wire::Closed(id, reason as u32),
            Effect::Invoked(id, key) => Wire::Invoked(id, key),
        })
        .collect()
}

/// The centre is what the server on the bus is given to decide with (`session_bus::notifications`).
impl Centre for Center {
    fn notify(&mut self, n: Incoming, now: Instant, at: u32) -> (u32, Vec<Wire>) {
        let id = self.notify_from(n, now, at);
        (id, wire(self.take_effects()))
    }

    fn close(&mut self, id: u32, now: Instant) -> Vec<Wire> {
        wire(self.close_from(id, now))
    }

    fn hide_all(&mut self) {
        Center::hide_all(self);
    }

    fn view(&self, serving: bool) -> NotifyView {
        Center::view(self, serving)
    }

    fn seen(&mut self) {
        Center::seen(self);
    }

    fn bubbles(&self) -> Vec<(u32, u32, bool)> {
        Center::bubbles(self).iter().map(|s| (s.entry.id, s.entry.revision, s.critical)).collect()
    }

    fn next_expiry(&self) -> Option<Instant> {
        Center::next_expiry(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The server's centre as what it is: the daemon starts the server with a `Center` and no other.
/// A mismatch (it cannot happen) reads and writes a detached one, never panics.
pub(crate) trait Centered {
    fn center(&self) -> &Center;
    /// The centre, for a change that emits nothing; the view and the bubbles are re-checked.
    fn center_mut(&mut self) -> &mut Center;
    /// The bar acts on the centre (a click, the bubble timer, the panel, a verb): its effects become
    /// signals while the name is held.
    fn act(&mut self, f: impl FnOnce(&mut Center) -> Vec<Effect>);
}

fn detached() -> &'static mut Center {
    Box::leak(Box::new(Center::new(&NotificationsConfig::default(), false)))
}

impl Centered for Notifications {
    fn center(&self) -> &Center {
        match self.centre().as_any().downcast_ref::<Center>() {
            Some(c) => c,
            None => detached(),
        }
    }

    fn center_mut(&mut self) -> &mut Center {
        match self.centre_mut().as_any_mut().downcast_mut::<Center>() {
            Some(c) => c,
            None => detached(),
        }
    }

    fn act(&mut self, f: impl FnOnce(&mut Center) -> Vec<Effect>) {
        let effects = f(self.center_mut());
        self.emit(wire(effects));
    }
}

pub mod app;
pub(crate) use app::{Out, serving, verb};
mod bubble_ctx;
mod bubbles;
pub mod bubbles_surface;
pub mod panel;
pub mod panel_app;
pub(crate) use panel_app::panel_opened;
mod service;
mod text;
pub(crate) use bubble_ctx::BubbleCtx;
pub use bubbles::{BATTERY_TAG, FAILED_TAG, holds as bubble_holds, moves as bubble_moves, start_scale as bubble_start_scale};
pub(crate) use bubbles_surface::{BubbleSurface, focused_output};
pub(crate) use panel::Panel;
pub(crate) use service::{NoticeOwner, NotifyService, Posting, refresh};
pub use text::{action, app_label, app_text, body_text, cap_bytes, glyph_for, hint_text, strip_markup, summary_text};

#[cfg(test)]
mod tests;

/// `desktop-entry`, else the app name: the identity an entry is keyed by.
fn identity_of(n: &Incoming) -> String {
    match n.desktop_entry.as_deref() {
        Some(d) if !d.is_empty() => d.to_string(),
        _ => n.app_name.clone(),
    }
}
