//! `CaptureEnd`, how a capture ended.

/// How a capture ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEnd {
    /// The command ended by itself: its exit code, None when a signal ended it.
    Exited(Option<i32>),
    /// The deadline passed first.
    TimedOut,
    /// A cap was passed first.
    Capped,
}
