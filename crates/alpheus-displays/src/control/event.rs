//! `Event`, what the compositor tells the controller.

use crate::model::head::Head;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The manager's `done`: every head as it now is.
    Done(Vec<Head>),
    /// The answers to the configuration sent with that generation.
    Succeeded(u64),
    Failed(u64),
    Cancelled(u64),
    /// That configuration could not be built (the compositor would raise a
    /// protocol error): never sent, answered as a refusal of its own.
    Invalid(u64),
}
