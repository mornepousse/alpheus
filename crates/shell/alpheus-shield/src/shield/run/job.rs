//! `Job`, what a worker thread runs: one command or one read.

/// What a worker thread runs: one command or one read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// `on` (true) or `off` (false).
    Switch(bool),
    /// `allow` for this device id.
    Allow(u32),
    /// `blocked`.
    List,
}
