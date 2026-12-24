//! `In`, one event the prompter is given.

use crate::prompt::answer::Answer;
use crate::prompt::caller::Caller;
use crate::prompt::kind::Kind;
use crate::prompt::variant::Variant;

pub enum In {
    Begin(Caller),
    Perform {
        caller: Caller,
        kind: Kind,
        changed: Vec<(String, Variant)>,
        exchange: String,
    },
    Stop(Caller),
    /// A unique name left the bus.
    Vanished(String),
    Answered(Answer),
    TimedOut,
}
