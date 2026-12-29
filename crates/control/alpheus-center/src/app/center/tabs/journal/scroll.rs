//! `Scroll`, where the journal's view stands in its entries.

/// Where the entries are shown from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// The newest entry is at the bottom, and stays there as entries come.
    Tail,
    /// Paused: this many of the shown entries lie below the screen.
    At(usize),
}
