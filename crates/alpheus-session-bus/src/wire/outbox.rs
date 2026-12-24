//! `Outbox`, where a client of the connection puts its calls.

use crate::wire::call::Call;

use crate::wire::call::call_id::CallId;

/// Where tray logic sends calls: the real `SessionBus`, or `FakeOutbox` in unit tests.
pub trait Outbox {
    /// Sends `call` (auto-start off) and expects an answer within TIMEOUT.
    fn call(&mut self, call: Call) -> CallId;
    /// Sends `call` with NO_REPLY_EXPECTED: no pending entry, no timer — calls whose answer nobody
    /// reads: dbusmenu `Event`, `RemoveMatch`, the appearance's `AddMatch`, the `ContextMenu`, `SecondaryActivate` and
    /// `Scroll` gestures.
    fn send(&mut self, call: Call);
}
