//! `Family`, the Theme tab's three lines of styles.

/// The Theme tab's three lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A full-width bar.
    Plain,
    /// One band, inset from the edges.
    Band,
    /// Several pieces.
    Split,
}
