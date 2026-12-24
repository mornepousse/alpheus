//! `JobEvent`, what a read sends back, and the read itself.

use crate::tools::nav::counts::Counts;
use crate::tools::nav::job::Job;
use crate::tools::nav::state_job::StateJob;
use crate::tools::read::why::{choices_of, state_of};
use alpheus_common::exec::executor::Executor;
use alpheus_launcher_kit::sources::capture::{capture_lines, capture_status};
use std::sync::atomic::{AtomicBool, Ordering};

/// What the reader hands back; the glue adds the open's generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEvent {
    /// One entry's state (None: unknown).
    State { entry: usize, state: Option<bool> },
    /// The states job is over (it ended, or `preempt` stopped it): the entries it did not read, and
    /// the counts so far (to resume with).
    /// Always the job's last event.
    StatesDone { unread: Vec<StateJob>, counts: Counts },
    /// The choices job's only event.
    Choices { entry: usize, token: u64, lines: Vec<String>, failed: bool },
}

/// Runs `job` here: a `State` per entry through `deliver` as each one ends (`preempt` checked
/// between entries), and returns the job's last event, for the caller to deliver once it has freed
/// its slot.
pub fn run_job(
    job: Job,
    exec: &dyn Executor,
    preempt: &AtomicBool,
    deliver: &mut dyn FnMut(JobEvent),
    note: &mut dyn FnMut(&str),
) -> JobEvent {
    match job {
        Job::States(jobs, mut counts) => {
            let mut rest = jobs.into_iter();
            let mut unread = Vec::new();
            let mut first = true;
            while let Some(j) = rest.next() {
                if !first && preempt.load(Ordering::Acquire) {
                    unread.push(j);
                    unread.extend(rest);
                    break;
                }
                first = false;
                let (state, why) = state_of(capture_status(&j.argv, exec));
                if let Some(why) = why {
                    let i = j.position;
                    note(&format!("tools: entry {i}: state {why}"));
                }
                match state {
                    Some(true) => counts.on += 1,
                    Some(false) => counts.off += 1,
                    None => counts.unknown += 1,
                }
                deliver(JobEvent::State { entry: j.entry, state });
            }
            if unread.is_empty() {
                let Counts { on, off, unknown } = counts;
                note(&format!("tools: states read ({on} on, {off} off, {unknown} unknown)"));
            }
            JobEvent::StatesDone { unread, counts }
        }
        Job::Choices { entry, position, argv, token } => {
            let (lines, failed, why) = choices_of(capture_lines(&argv, exec));
            if let Some(why) = why {
                let (i, k) = (position, lines.len());
                note(&format!("tools: entry {i}: choices {why}, {k} kept"));
            }
            JobEvent::Choices { entry, token, lines, failed }
        }
        // A folder's names are delivered as a choices read's lines: the level, its token check and
        // its drawing are the same. Never the folder or a name in a note.
        Job::Folder { entry, dir, token } => match alpheus_base::files::images::list(&dir, alpheus_base::files::images::MAX_FILES) {
            Ok(listing) => {
                if listing.cut {
                    let n = listing.names.len();
                    note(&format!("tools: folder cut, {n} kept"));
                }
                JobEvent::Choices { entry, token, lines: listing.names, failed: false }
            }
            Err(_) => {
                note("tools: folder read failed");
                JobEvent::Choices { entry, token, lines: Vec::new(), failed: true }
            }
        },
    }
}
