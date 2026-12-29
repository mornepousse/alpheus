//! `Held`, one entry held with its text folded for the filter.

use crate::app::center::tabs::journal::JournalView;
use crate::diagnostics::journal::Entry;
use crate::fuzzy;

/// One entry held, with its text folded once for the local filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub entry: Entry,
    haystack: String,
}

impl Held {
    pub(super) fn new(entry: Entry) -> Held {
        let haystack = fuzzy::fold_str(&format!("{} {} {}", entry.message, entry.ident, entry.unit));
        Held { entry, haystack }
    }
}

impl JournalView {
    /// Whether the entry passes the text filter (a substring of message, identifier or unit, case
    /// and accents folded).
    pub(super) fn passes(&self, h: &Held, needle: &str) -> bool {
        needle.is_empty() || h.haystack.contains(needle)
    }
}
