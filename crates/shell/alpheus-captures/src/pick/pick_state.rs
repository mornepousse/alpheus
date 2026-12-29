//! `PickState`, where a pick stands.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickState {
    Picking,
    /// Picked at this logical position.
    Picked((f64, f64)),
    Cancelled,
}
