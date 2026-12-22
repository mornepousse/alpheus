//! The surfaces that take the screen alone.
//!
//! See: docs/features/bar.md

/// The surfaces that take the screen alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Launcher,
    Notes,
    Select,
    Pick,
}
