//! How the centre takes a notification in: the rules, the ids, replacement and merging.

use crate::notify::{
    center::{Center, MAX_LIVE, MERGE_WINDOW, Rule, Slot},
    close_reason::CloseReason,
    effect::Effect,
    entry::Entry,
    text::{app_label, glyph_for},
    timeouts::timeout,
};
use alpheus_config::notify::rule_action::RuleAction;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Instant;

impl Center {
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
            value: n.value,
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
                    && s.entry.value == n.value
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
}

/// The id after `id`: never 0 (u32::MAX wraps to 1).
fn next_after(id: u32) -> u32 {
    id.checked_add(1).unwrap_or(1)
}

/// `desktop-entry`, else the app name: the identity an entry is keyed by.
fn identity_of(n: &Incoming) -> String {
    match n.desktop_entry.as_deref() {
        Some(d) if !d.is_empty() => d.to_string(),
        _ => n.app_name.clone(),
    }
}
