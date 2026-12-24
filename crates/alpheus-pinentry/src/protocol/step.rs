//! `Step`, what the program does with a line.

use crate::protocol::card_ask::CardAsk;

/// What the program does with a line.
#[derive(Debug)]
pub enum Step {
    /// Write this line: `OK` or a fixed `ERR`.
    Reply(&'static str),
    /// Write `D <text>`, then `OK`.
    Info(String),
    /// Show the card; the program answers when it is answered.
    Card(CardAsk),
    /// Write `OK` and end.
    Bye,
    /// Nothing to write: an empty line or an Assuan comment (`#`).
    Quiet,
}
