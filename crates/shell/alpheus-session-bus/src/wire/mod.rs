//! The connection to the session bus and what crosses it: the names, the typed calls, their messages.

/// Re-exported so the notifications consumer (notify/notifications.rs) passes messages through
/// without naming the dbus crate (guardrails: DBUS_FILES).
pub use dbus::Message;

pub mod address;
pub mod call;
pub mod incoming;
pub mod messages;
pub mod names;
pub mod outbox;
pub mod session_bus;

#[cfg(test)]
mod tests;
