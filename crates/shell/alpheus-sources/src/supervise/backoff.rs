//! `Backoff`, the delay before a source that went down is started again.

use std::time::Duration;

pub const MAX_DELAY: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct Backoff {
    next: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Backoff::new()
    }
}

impl Backoff {
    pub fn new() -> Self {
        Backoff { next: Duration::from_secs(1) }
    }

    /// Delay before the next attempt; the following one doubles (30 s at most).
    pub fn next_delay(&mut self) -> Duration {
        let d = self.next;
        self.next = (d * 2).min(MAX_DELAY);
        d
    }

    /// The source worked: the next outage starts over from 1 s.
    pub fn on_success(&mut self) {
        self.next = Duration::from_secs(1);
    }
}
