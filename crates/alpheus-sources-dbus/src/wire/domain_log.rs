//! `DomainLog`, the per-domain rate limit of the outage log lines.

use crate::wire::domain::DOMAINS;
use crate::wire::domain::Domain;

/// Per-domain log rate limiting: `read` runs again,
/// fresh, on every backoff round — a new `session`, a new `SystemState` —
/// so without state that outlives one round, a domain stuck down would
/// repeat the same log line every round, forever. One `DomainLog` lives for
/// as long as the D-Bus thread does (owned by `start`'s closure, across
/// every `run_supervised` round), not reset by a fresh `SystemState`.
#[derive(Debug, Default)]
pub struct DomainLog([bool; DOMAINS.len()]);

impl DomainLog {
    /// Whether this failure of `d` is worth a line: the first one, or the
    /// first since its last success. Records the new state either way.
    pub(crate) fn note_failure(&mut self, d: Domain) -> bool {
        let i = domain_index(d);
        let first = !self.0[i];
        self.0[i] = true;
        first
    }

    /// `d` just succeeded: its next failure is worth a line again.
    pub(crate) fn note_success(&mut self, d: Domain) {
        self.0[domain_index(d)] = false;
    }
}

/// `d`'s index into `DomainLog`'s per-domain array.
fn domain_index(d: Domain) -> usize {
    match d {
        Domain::Network => 0,
        Domain::Bluetooth => 1,
        Domain::Battery => 2,
        Domain::Power => 3,
        Domain::Units => 4,
    }
}
