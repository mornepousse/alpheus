//! `Event`, what the conversation tells the card.

use crate::helper::line::HelperLine;

/// What a readable helper turned out to be.
#[derive(PartialEq, Eq)]
pub enum Event {
    /// Not the current session (or none): remove the source.
    Stale,
    /// The conversation goes on.
    Open(Vec<HelperLine>),
    /// `SUCCESS`: the session is released.
    Authenticated(Vec<HelperLine>),
    /// `FAILURE`: the session is released. `restart`: it asked at least one question, so a new
    /// session may start at once; otherwise it would only fail again, and the card waits for Enter.
    Failed { lines: Vec<HelperLine>, restart: bool },
}
