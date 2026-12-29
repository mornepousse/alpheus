//! `ResourcesAction`, what the resources popup asks of its wiring.

/// What a key or the pointer asks of the wiring (`app.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourcesAction {
    /// The popup did not change.
    Nothing,
    /// The popup changed: draw it again.
    Redraw,
    /// Run `[actions] resources`, then close.
    Monitor,
    /// Escape: close the popup.
    Close,
}
