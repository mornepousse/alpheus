//! What is selected in the notification panel, by what it is.

/// What is selected, by what it is rather than by its row: arrivals and removals above it move
/// its row, never the selection off it (as `alpheus_status::media::popup::chosen::Chosen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    Card,
    /// A history entry, by notification id.
    Entry(u32),
    Dnd,
    Clear,
}
