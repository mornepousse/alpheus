//! `RunOutcome`, how a job ended, as the worker saw it.

/// How a job ended, as the worker saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    /// The command's exit code; None when a signal ended it.
    Exited(Option<i32>),
    TimedOut,
    /// The output passed its cap (the command was killed).
    Capped,
    NotFound,
    CouldNotStart,
    /// The worker panicked.
    WorkerFailed,
}
