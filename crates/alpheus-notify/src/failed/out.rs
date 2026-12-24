//! `Out`, what the failed units' notice answered.

use alpheus_vocab::vocab::Incoming;

/// What the notice answered: a bubble for the service, or nothing.
#[must_use]
#[derive(Debug)]
pub enum Out {
    Nothing,
    Notice(Box<Incoming>),
}
