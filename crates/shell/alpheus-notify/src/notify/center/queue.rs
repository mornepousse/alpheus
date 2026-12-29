//! The bubbles that show, in their order, and their expiries.

use crate::notify::{
    center::{Center, Slot},
    close_reason::CloseReason,
    effect::Effect,
    shown::Shown,
};
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Instant;

impl Center {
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
    pub(super) fn arm(&mut self, now: Instant) {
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

    /// The earliest expiry over the live notifications; None at rest or with sticky ones only.
    pub fn next_expiry(&self) -> Option<Instant> {
        self.slots.iter().filter_map(|s| s.expiry).min()
    }

    /// Whether `s` is a bubble `bubbles` may draw: live, and critical under do-not-disturb.
    pub(super) fn shows(&self, s: &Slot) -> bool {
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
}
