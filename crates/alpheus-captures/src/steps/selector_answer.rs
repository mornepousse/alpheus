//! `SelectorAnswer`, what the area selector answered.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;

/// What the area selector answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorAnswer {
    /// An area, in the output's logical pixels.
    Area(Rect),
    /// The user ended it (Esc, a click without a drag, focus taken, another surface opened): silent.
    Cancelled,
    /// It could not open, or the compositor took it away (its layer closed, its output gone).
    Failed,
}
