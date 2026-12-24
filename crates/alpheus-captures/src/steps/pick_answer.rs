//! `PickAnswer`, what the colour picker answered.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use alpheus_common::theme::rgb::Rgb;

/// What the colour picker answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickAnswer {
    /// The colour of the pixel under the pointer, in the frozen frame.
    Colour(Rgb),
    /// The user ended it (Esc, a right click, focus taken, another surface opened): silent.
    Cancelled,
    /// It could not open, or the compositor took it away (its layer closed, its output gone).
    Failed,
}
