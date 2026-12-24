//! `Rect`, a rectangle of whole pixels.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// A rectangle of whole pixels, `x` and `y` of its top-left corner. A logical area (origin at the
/// output's top left, never negative, never empty) when it comes from the selector, a buffer area
/// after `screencopy::map_area`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
