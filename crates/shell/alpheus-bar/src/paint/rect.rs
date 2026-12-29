//! `Rect`, a rectangle of a surface in logical px: what an opaque region is made of.

/// A rectangle in logical px, surface-local: what `wl_region.add` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
