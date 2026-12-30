//! `Backoff`, the delay before a source that went down is started again.

use std::time::Duration;

pub const MAX_DELAY: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct Backoff {
    next: Duration,
    cap: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Backoff::new()
    }
}

impl Backoff {
    pub fn new() -> Self {
        Backoff::with_cap(MAX_DELAY)
    }

    /// Delays that stop growing at `cap` instead of [`MAX_DELAY`].
    pub fn with_cap(cap: Duration) -> Self {
        Backoff { next: Duration::from_secs(1), cap }
    }

    /// Delay before the next attempt; the following one doubles (up to the cap).
    pub fn next_delay(&mut self) -> Duration {
        let d = self.next;
        self.next = (d * 2).min(self.cap);
        d
    }

    /// The source worked: the next outage starts over from 1 s.
    pub fn on_success(&mut self) {
        self.next = Duration::from_secs(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delays(mut b: Backoff, n: usize) -> Vec<u64> {
        (0..n).map(|_| b.next_delay().as_secs()).collect()
    }

    #[test]
    fn the_default_delay_stops_growing_at_30_s() {
        assert_eq!(delays(Backoff::new(), 8), [1, 2, 4, 8, 16, 30, 30, 30]);
    }

    #[test]
    fn a_given_cap_replaces_the_default_and_a_success_starts_over() {
        let mut b = Backoff::with_cap(Duration::from_secs(5));
        assert_eq!([b.next_delay(), b.next_delay(), b.next_delay(), b.next_delay(), b.next_delay()].map(|d| d.as_secs()), [1, 2, 4, 5, 5]);
        b.on_success();
        assert_eq!(delays(b, 4), [1, 2, 4, 5]);
    }
}
