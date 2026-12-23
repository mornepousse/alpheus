//! `Wire`, what the notification centre tells the wire to emit.

/// What the centre tells the wire to emit: `NotificationClosed(id, reason)` or `ActionInvoked(id, key)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wire {
    Closed(u32, u32),
    Invoked(u32, String),
}
