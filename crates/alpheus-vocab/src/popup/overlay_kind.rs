//! `OverlayKind`, the surfaces that take the screen alone.

/// The surfaces that take the screen alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Launcher,
    Notes,
    Select,
    Pick,
}
