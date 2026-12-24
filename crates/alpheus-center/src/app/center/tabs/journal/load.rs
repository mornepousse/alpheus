//! `Load`, what the journal's view is waiting for.

/// How the last read ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    /// Nothing asked yet (the picker is open and no unit chosen).
    Idle,
    /// The first read of this query is out.
    Reading,
    Ready,
    Failed(String),
}
