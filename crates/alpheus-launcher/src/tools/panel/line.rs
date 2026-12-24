//! `Line`, a row of the list as the pane places it.

use crate::tools::panel::panel_row::PanelRow;

/// A line of the list: a section label, or the first of a tool's two (`tool` indexes the
/// selectable rows, `Panel::tools` at home). `at` and `height` are in eighths of a row.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub at: usize,
    pub height: usize,
    pub row: PanelRow,
    pub tool: usize,
}

impl Line {
    /// Whether this is a tool drawn whole in a pane of `capacity` eighths from `start`: a tool cut
    /// by the pane's edge is not drawn (nor its capsule, nor does a click or a letter reach it).
    pub fn drawn(&self, start: usize, capacity: usize) -> bool {
        matches!(self.row, PanelRow::Tool(_)) && self.at >= start && self.at + self.height <= start + capacity
    }
}
