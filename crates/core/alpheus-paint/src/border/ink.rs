//! `Ink`, where the ink of a capital letter sits in its row.

/// Pixels between a row's edges and the ink of a capital letter in it: what `Frame::new`
/// measures the visible margin from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ink {
    /// Left of the cell to the first inked column.
    pub left: u32,
    /// Top of the row to the first inked line.
    pub top: u32,
    /// Last inked line to the bottom of the row.
    pub bottom: u32,
}
