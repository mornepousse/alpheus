//! `PickInput`, what the surface tells the picker.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// What the surface tells the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickInput {
    /// The pointer is at this logical position on the surface.
    Motion(f64, f64),
    /// A left click or Enter: the pixel under the pointer.
    Pick,
    /// Escape or a right click.
    Cancel,
}
