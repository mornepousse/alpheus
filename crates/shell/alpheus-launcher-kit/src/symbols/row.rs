//! `Row`, a hit of the symbol ranking: where its two lines are.

use super::set::Set;

/// A hit of the ranking: the byte offsets of the row's English and French lines, and whether the
/// French name was the one that matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Row {
    pub set: Set,
    pub en: u32,
    pub fr: u32,
    pub french: bool,
}
