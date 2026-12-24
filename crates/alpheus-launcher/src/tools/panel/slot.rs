//! `Slot`, where a row sits in the pane.

/// A row of a list of labels and items, whatever they hold: the panel's `Line` without its row.
/// `at` is where it is drawn (its gap above is before it) and `height` what it takes, both in
/// eighths of a row.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub at: usize,
    pub item: bool,
    pub height: usize,
    /// The item's index among the items; a label's, the next item's.
    pub tool: usize,
}
