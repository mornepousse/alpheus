//! `Unavailable`, why no card can be shown.

/// Why no card can be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// No compositor to talk to.
    NoDisplay,
    /// The compositor lacks what the card needs (layer shell, shared memory), or the card could
    /// not be set up on it (font, loop, buffer pool).
    MissingGlobal,
}
