//! `ShieldMail`, what a worker mails back to the loop.

use crate::shield::run::job::Job;
use crate::shield::run::run_outcome::RunOutcome;
use crate::shield::usb::Parsed;

/// What a worker mails back to the loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShieldMail {
    Done {
        job: Job,
        /// The attempt the job belongs to: a report for one that already ended only frees its slot.
        generation: u64,
        outcome: RunOutcome,
        /// A listing, parsed on the worker (bounded): the loop never handles raw output.
        listed: Option<Parsed>,
    },
}

impl ShieldMail {
    pub fn worker_failed(job: Job, generation: u64) -> ShieldMail {
        ShieldMail::Done { job, generation, outcome: RunOutcome::WorkerFailed, listed: None }
    }
}
