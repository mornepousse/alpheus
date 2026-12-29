//! `SelKey`, the keys the selector answers to.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// The keys the selector answers to, as the surface turns them from keysyms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelKey {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
    /// Space went down: while it is held the selection moves instead of resizing.
    SpaceDown,
    SpaceUp,
}
