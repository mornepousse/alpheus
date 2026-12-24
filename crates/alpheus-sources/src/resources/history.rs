//! `History`, the last 60 samples in a fixed ring, for the graphs.

use crate::resources::sample::Sample;

/// Samples kept for the resources popup's graphs.
pub const HISTORY: usize = 60;

/// The last HISTORY samples, oldest first; inline, written in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    ring: [Sample; HISTORY],
    next: usize,
    len: usize,
}

impl Default for History {
    fn default() -> Self {
        Self { ring: [Sample::default(); HISTORY], next: 0, len: 0 }
    }
}

impl History {
    pub fn push(&mut self, s: Sample) {
        self.ring[self.next] = s;
        self.next = (self.next + 1) % HISTORY;
        self.len = (self.len + 1).min(HISTORY);
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The kept samples, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Sample> + '_ {
        // Full: the oldest sits at `next`. Not full: the samples are ring[..len], in order.
        let (first, second) = if self.len == HISTORY {
            (&self.ring[self.next..], &self.ring[..self.next])
        } else {
            (&self.ring[..self.len], &self.ring[..0])
        };
        first.iter().chain(second.iter())
    }
}
