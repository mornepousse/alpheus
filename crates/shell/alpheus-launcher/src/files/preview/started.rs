//! `Started`, what asking for a loader came to.

/// What asking for a loader came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    Yes,
    /// One is running: its result starts the next one if it is stale.
    Busy,
    Failed,
}
