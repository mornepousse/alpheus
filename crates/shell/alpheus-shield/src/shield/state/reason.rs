//! `Reason`, why a command or a read failed: the closed list of the log's words.

use crate::shield::run::run_outcome::RunOutcome;

/// Why a command or a read failed: the closed list of the log's `<reason>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Exit(i32),
    Killed,
    OutputTooLong,
    NoChangeAfter,
    NoChangeIn60,
    TimedOut,
    NotFound,
    CouldNotStart,
}

impl Reason {
    pub fn text(&self) -> String {
        match self {
            Reason::Exit(n) => format!("exit {n}"),
            Reason::Killed => "killed".into(),
            Reason::OutputTooLong => "output too long".into(),
            Reason::NoChangeAfter => "no change after the command".into(),
            Reason::NoChangeIn60 => "no change in 60 s".into(),
            Reason::TimedOut => "timed out".into(),
            Reason::NotFound => "program not found".into(),
            Reason::CouldNotStart => "could not start".into(),
        }
    }
}

/// A job's end as the reason it failed; `switch`: a cap is not a failure of its own (the flag decides).
pub(super) fn reason_of(outcome: RunOutcome, switch: bool) -> Reason {
    match outcome {
        RunOutcome::Exited(Some(n)) => Reason::Exit(n),
        RunOutcome::Exited(None) => Reason::Killed,
        RunOutcome::TimedOut if switch => Reason::NoChangeIn60,
        RunOutcome::TimedOut => Reason::TimedOut,
        RunOutcome::Capped => Reason::OutputTooLong,
        RunOutcome::NotFound => Reason::NotFound,
        RunOutcome::CouldNotStart | RunOutcome::WorkerFailed => Reason::CouldNotStart,
    }
}
