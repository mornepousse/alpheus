//! `Placement`, where a screen is put: the origin, beside another, or at coordinates.

use super::align::Align;
use super::relation::Relation;

/// Placement of a screen. `Absolute`: offset from the origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    Origin,
    Relative { relation: Relation, reference: String, align: Align },
    Absolute { x: i32, y: i32 },
}
