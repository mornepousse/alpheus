//! The cap on the connections in flight: the count and the refusal past `MAX_CONNECTIONS`.

use crate::shell::socket::limits::MAX_CONNECTIONS;
use std::cell::Cell;

/// Whether a newly accepted connection is refused for being the
/// `MAX_CONNECTIONS + 1`th at once: `watch_connection`'s only
/// stateful decision, pulled out so it is tested without a socket.
pub(super) fn too_many_connections(inflight: usize) -> bool {
    inflight >= MAX_CONNECTIONS
}

/// One more connection tracked: the increment half of `watch_connection`'s
/// inflight bookkeeping, pulled out (alongside `untrack_connection`) so the
/// count itself — not just the cap check above — is tested without a
/// socket or calloop.
pub(super) fn track_connection(inflight: &Cell<usize>) {
    inflight.set(inflight.get() + 1);
}

/// The matching decrement, whatever ends the connection (answered, failed,
/// expired, or a source that never even got registered).
pub(super) fn untrack_connection(inflight: &Cell<usize>) {
    inflight.set(inflight.get().saturating_sub(1));
}
