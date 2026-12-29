//! `Step`, where a Bluetooth action is: the call it is waiting on.
//!
//! Never: call BlueZ itself, put a device in a log line, or panic.
//! See: docs/features/quick-settings.md

/// Where an action is: the call it is waiting on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Power,
    Connect,
    Disconnect,
    Pair,
    /// The `Trusted` property set after a pairing.
    Trust,
    /// The connect that follows a pairing's trust.
    ConnectAfterPair,
    Forget,
}
