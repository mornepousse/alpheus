//! `Target`, what a text box of the Settings tab edits.

use crate::app::center::tabs::settings::night::Field;

/// What the box is changing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The whole value of a text or a path.
    Value,
    /// One entry of a free list.
    Entry(usize),
    /// A new entry of a free list.
    Add,
    /// One field of the night light's group.
    Night(Field),
}
