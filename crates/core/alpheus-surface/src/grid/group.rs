//! `Group`, one block of the bar's grid.

use crate::grid::group_kind::GroupKind;
use crate::grid::hue::Hue;

/// One block: cells [start, end) of the bar's grid, its pads included under the block styles;
/// `hue`, its first module's hue (`pills`), None when that module has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub kind: GroupKind,
    pub start: u16,
    /// Excluded.
    pub end: u16,
    pub hue: Option<Hue>,
}
