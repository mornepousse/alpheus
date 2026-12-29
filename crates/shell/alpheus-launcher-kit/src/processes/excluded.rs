//! `Excluded`, the processes the kill list never offers nor signals.

/// What `rows` never offers, besides PID 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub pids: Vec<i32>,
    /// Process names (the `comm` of `stat`).
    pub comms: Vec<String>,
}
