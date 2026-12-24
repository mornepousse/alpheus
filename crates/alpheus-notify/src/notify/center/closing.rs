//! How a notification ends: closed, invoked, removed or cleared.

use crate::notify::{center::Center, close_reason::CloseReason, effect::Effect};
use std::time::Instant;

impl Center {
    /// `CloseNotification` from the bus: closes `id` unless it is one of alpheus's own notices.
    pub fn close_from(&mut self, id: u32, now: Instant) -> Vec<Effect> {
        match self.position(id) {
            Some(i) if !self.slots[i].own => self.close(id, CloseReason::Closed, now),
            _ => Vec::new(),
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

    /// What `notify` closed on its own (a critical demoted by a flood), taken.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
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
}
