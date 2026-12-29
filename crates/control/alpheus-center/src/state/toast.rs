//! `Toast`, a message that goes away.

use std::time::Instant;

/// A corner message that disappears at `until` (see `TOAST_TTL`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
}
