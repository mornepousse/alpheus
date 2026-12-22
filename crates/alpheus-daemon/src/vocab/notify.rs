//! What the bell shows.
//!
//! See: docs/features/notifications.md

/// What the bell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyView {
    pub unread: u16,
    pub dnd: bool,
    /// The name is ours (another server, mako, holds it otherwise).
    pub serving: bool,
}
