//! `ActionList`, Ctrl+K's open list on a row.

use crate::matching::source::Source;

/// Ctrl+K's open list: the row it was opened on and the action picked (an index into
/// `action_row::row_actions`). A new ranking or a click closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionList {
    pub source: Source,
    pub picked: usize,
}
