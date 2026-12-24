//! `Incoming`, what the connection hands back when it is read.

use crate::wire::Message;

use crate::wire::call::Call;

use crate::wire::call::call_id::CallId;

use crate::wire::call::call_error::CallError;

/// What the connection delivers, in arrival order.
#[derive(Debug)]
pub enum Incoming {
    /// The answer to `id` (method return or error) — or its timeout, from `expire`.
    Answer {
        id: CallId,
        call: Call,
        result: Result<Message, CallError>,
    },
    Signal(Message),
    /// A method call addressed to the daemon (the watcher serves it; anything else is refused).
    MethodCall(Message),
    /// The connection is gone (bus died): the tray empties, no retry.
    Closed,
}
