//! `JournalRead`, what a journal read brought.

use crate::diagnostics::journal::Entry;

/// What a journal read brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalRead {
    pub entries: Vec<Entry>,
    /// More was there than the read was allowed to take.
    pub capped: bool,
    /// The deadline passed first: what came before it is shown.
    pub timed_out: bool,
}
