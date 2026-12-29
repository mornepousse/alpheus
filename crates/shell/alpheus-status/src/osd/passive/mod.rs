//! `Passive`, the trigger memory of a value that has no level to move.

use crate::osd::watch::GRACE;
use std::time::Instant;

pub mod kinds;
pub mod track_watch;

/// One passive value's trigger memory: the first value after its source (re)starts is the baseline,
/// a `GRACE` follows it, then a change of value shows. The same rules as `Watch::sound`'s, for a
/// value that has no level to move. See docs/decisions.md, "An OSD kind is opt-in and brings the
/// source it reads".
#[derive(Debug, Clone)]
pub struct Passive<T> {
    last: Option<T>,
    grace: Option<Instant>,
}

impl<T> Default for Passive<T> {
    fn default() -> Self {
        Passive { last: None, grace: None }
    }
}

impl<T: PartialEq + Clone> Passive<T> {
    /// A value at `now` (None: the source went down, or has nothing to say); Some: show it.
    pub fn hear(&mut self, value: Option<T>, now: Instant) -> Option<T> {
        let Some(new) = value else {
            self.last = None;
            self.grace = None;
            return None;
        };
        // `replace` keeps the new value and gives back the old one: None for the baseline.
        match self.last.replace(new.clone()) {
            None => {
                self.grace = Some(now + GRACE);
                None
            }
            Some(old) if old == new => None,
            // Inside the grace: before its end (at exactly its end it is over).
            Some(_) if self.grace.is_some_and(|end| now < end) => None,
            Some(_) => Some(new),
        }
    }
}
