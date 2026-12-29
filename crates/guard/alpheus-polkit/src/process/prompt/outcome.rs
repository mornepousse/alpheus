//! `PromptOutcome`, how the prompt ended, read from its exit status.

use std::process::ExitStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptOutcome {
    Authenticated,
    Cancelled,
    Failed,
}

impl PromptOutcome {
    /// 0 authenticated, 1 cancelled, anything else (2, a signal) failed.
    pub fn of(status: ExitStatus) -> PromptOutcome {
        match status.code() {
            Some(0) => PromptOutcome::Authenticated,
            Some(1) => PromptOutcome::Cancelled,
            _ => PromptOutcome::Failed,
        }
    }
}
