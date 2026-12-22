//! What a Shield transition reads of the rest of the daemon, given by the root.

use std::time::Instant;

/// What a transition reads of the rest of the daemon.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ctx {
    /// The flag's directory is watched (else it is read again after each command, at each panel
    /// open and at a switch's deadline, never on a timer).
    watched: bool,
    /// The quick panel is open: a listing is kept for it and shown in it.
    quick_open: bool,
    now: Instant,
}

impl Ctx {
    pub(crate) fn new(watched: bool, quick_open: bool, now: Instant) -> Ctx {
        Ctx { watched, quick_open, now }
    }

    /// The instant the transition runs at.
    pub(crate) fn now(self) -> Instant {
        self.now
    }

    pub(crate) fn watched(self) -> bool {
        self.watched
    }

    pub(crate) fn quick_open(self) -> bool {
        self.quick_open
    }
}
