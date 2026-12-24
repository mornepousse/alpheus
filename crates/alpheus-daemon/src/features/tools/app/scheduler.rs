//! `Scheduler`, the order in which the Tools menu's reads run: one job at a time, the choices first.

use alpheus_launcher::tools::nav::counts::Counts;
use alpheus_launcher::tools::nav::job::Job;
use alpheus_launcher::tools::nav::state_job::StateJob;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The reader's schedule: one job at a time, a waiting choices read first (it is what the person
/// is looking at), the unread states behind it. A job belongs to an open (`generation`); one whose
/// open is gone is never started (a state command is the user's), and any last delivery, stale
/// ones too, frees the slot.
pub struct Scheduler {
    running: bool,
    choices: Option<(u64, Job)>,
    states: Option<(u64, Job)>,
    /// Raised while a choices read waits behind a running job: the states read stops after its
    /// current entry. Lowered each time a job starts.
    pub preempt: Arc<AtomicBool>,
}

impl Scheduler {
    pub fn new() -> Scheduler {
        Scheduler { running: false, choices: None, states: None, preempt: Arc::new(AtomicBool::new(false)) }
    }

    /// Queues `job` for open `generation`; the job to start now, if the reader is free.
    pub fn offer(&mut self, generation: u64, job: Job, current: Option<u64>) -> Option<(u64, Job)> {
        match job {
            Job::Choices { .. } | Job::Folder { .. } => {
                if self.running {
                    self.preempt.store(true, Ordering::Release);
                }
                self.choices = Some((generation, job));
            }
            Job::States(..) => self.states = Some((generation, job)),
        }
        self.next(current)
    }

    /// The open is gone (closed or failed): a running states read stops after its current entry,
    /// so a dead menu's user `state` commands do not go on.
    pub fn stop(&self) {
        self.preempt.store(true, Ordering::Release);
    }

    /// The states a preempted read left, behind whatever waits (nothing when the open is gone).
    pub fn resume(&mut self, generation: u64, unread: Vec<StateJob>, counts: Counts, current: Option<u64>) {
        if !unread.is_empty() && current == Some(generation) {
            self.states = Some((generation, Job::States(unread, counts)));
        }
    }

    /// A last delivery arrived (or a start failed): the slot is free; the job to start next.
    pub fn finished(&mut self, current: Option<u64>) -> Option<(u64, Job)> {
        self.running = false;
        self.next(current)
    }

    fn next(&mut self, current: Option<u64>) -> Option<(u64, Job)> {
        if self.running {
            return None;
        }
        // What belongs to another open is dropped here, not kept for a later one.
        let (choices, states) = (of_open(self.choices.take(), current), of_open(self.states.take(), current));
        let (job, rest) = match choices {
            Some(c) => (Some(c), states),
            None => (states, None),
        };
        self.states = rest;
        if job.is_some() {
            self.preempt.store(false, Ordering::Release);
            self.running = true;
        }
        job
    }
}

/// `job` if it belongs to the open `current`, else None.
fn of_open(job: Option<(u64, Job)>, current: Option<u64>) -> Option<(u64, Job)> {
    match job {
        Some((generation, job)) if Some(generation) == current => Some((generation, job)),
        _ => None,
    }
}

impl Default for Scheduler {
    fn default() -> Self {
        Scheduler::new()
    }
}
