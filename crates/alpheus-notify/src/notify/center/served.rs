//! The centre as the server on the bus is given it (`Centre`).

use crate::notify::{center::Center, effect::Effect};
use alpheus_sources::session::{centre::Centre, wire::Wire};
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Instant;

/// The centre is what the server on the bus is given to decide with (`alpheus_session_bus::notify::notifications`).
impl Centre for Center {
    type Effect = Effect;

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
}

fn wire(effects: Vec<Effect>) -> Vec<Wire> {
    effects.into_iter().map(Wire::from).collect()
}
