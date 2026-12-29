//! `Resources`, the latest reading and the history the bar keeps.

use crate::resources::history::History;
use crate::resources::sample::Sample;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resources {
    /// The latest reading: `push` is its only writer, so it is always the ring's newest sample.
    last: Option<Sample>,
    pub history: History,
}

impl Resources {
    /// The latest reading, None before the first.
    pub fn last(&self) -> Option<Sample> {
        self.last
    }

    /// Adds a reading; true if the display may have changed.
    pub fn push(&mut self, s: Sample) -> bool {
        let changed = self.last != Some(s);
        self.last = Some(s);
        self.history.push(s);
        changed
    }
}
