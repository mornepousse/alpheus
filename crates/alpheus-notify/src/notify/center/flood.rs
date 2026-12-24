//! The centre's guards against a flood: the token buckets and the demotions.

use crate::notify::{
    center::{BUCKET, Bucket, Center, MAX_BUCKETS, MAX_LIVE},
    close_reason::CloseReason,
    effect::Effect,
};
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Instant;

impl Center {
    /// A token from `identity`'s bucket. A new identity gets a bucket once the full ones are
    /// forgotten and fewer than MAX_BUCKETS remain; otherwise none.
    pub(super) fn take_token(&mut self, identity: &str, now: Instant) -> bool {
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
    pub(super) fn would_show(&self, identity: &str, critical: bool, now: Instant) -> bool {
        critical || (!self.dnd && self.live_count() < MAX_LIVE && self.has_token(identity, now))
    }

    /// The oldest live bubble that is not critical goes to the history, closed as expired (the live
    /// cap reached by a critical one; criticals are at most `max_visible` × 2 ≤ 16 of the 32).
    pub(super) fn demote_oldest_normal(&mut self) {
        if let Some(s) = self.slots.iter_mut().rev().find(|s| s.entry.live && s.entry.urgency != Urgency::Critical) {
            s.entry.live = false;
            s.expiry = None;
            self.effects.push(Effect::Closed(s.entry.id, CloseReason::Expired));
        }
    }

    /// Live criticals beyond `max_visible` × 2 (a flood never blocks a real one): the oldest go to
    /// the history, closed as expired.
    pub(super) fn demote_criticals(&mut self) {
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
}
