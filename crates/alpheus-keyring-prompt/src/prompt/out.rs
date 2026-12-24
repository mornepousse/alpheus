//! `Out`, what the prompter asks to be written on the bus or done to the card.

use crate::prompt::caller::Caller;
use crate::prompt::variant::Variant;

pub enum Out {
    /// `PromptReady(reply, props, exchange)` on the caller's callback; `reply` is `""`, `"yes"` or
    /// `"no"`.
    Ready {
        to: Caller,
        reply: &'static str,
        props: Vec<(String, Variant)>,
        exchange: String,
    },
    /// `PromptDone()` on the caller's callback.
    Done(Caller),
    /// The error reply of the method call just made.
    Error {
        to: Caller,
        name: &'static str,
    },
    ShowCard,
    UpdateCard,
    HideCard,
    ArmDeadline,
    DisarmDeadline,
    /// Nothing active and nobody waiting: the program may arm its exit.
    Idle,
}
