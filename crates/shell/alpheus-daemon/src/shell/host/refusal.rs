//! Why an ask was refused.

use super::types::Asked;

/// Why an ask was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A later ask of the same pass took its place: the one that did.
    Superseded(Asked),
    /// A tooltip never replaces an ask of another kind waiting in the pass.
    Outranked,
    /// A tooltip gives way to an overlay.
    Overlay,
    /// The owner took the ask back at `Prepare` (a tooltip whose pointer left).
    Withdrawn,
    /// `Prepare` failed (no shell, no configured bar, no pool, no positioner): nothing was closed.
    Unavailable,
    /// The surface could not be created after the close.
    Failed,
    /// The refresh hit its step bound.
    Bound,
}
