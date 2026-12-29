//! `PlaceChoice`, where an output goes when it is placed.

use alpheus_ipc::displays::geometry::relation::Relation;

/// Placement chosen in the panel. `Free`: current position, not
/// reproducible through a relation (offered only in that case).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceChoice {
    Free,
    Origin,
    Rel(Relation),
}
