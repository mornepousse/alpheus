//! `Got`, what the line reader has for the session.

/// What the line reader has for the session.
pub enum Got {
    Line(String),
    /// A line past `MAX_LINE`, dropped up to its end.
    TooLong,
}
