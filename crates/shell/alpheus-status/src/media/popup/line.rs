//! `Line`, one row of the media popup.

/// One row of the popup, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Title,
    Artist,
    Time,
    Buttons,
    /// A blank row the painter draws as a 1 px line.
    Separator,
    /// The n-th of `Players::shown()`.
    Player(usize),
}
