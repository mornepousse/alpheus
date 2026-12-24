//! The one thread that reads the tools' states and choices.

use crate::tools::nav::counts::Counts;
use crate::tools::nav::job::Job;
use crate::tools::read::job_event::{JobEvent, run_job};
use alpheus_base::log::write as log;
use alpheus_common::exec::executor::Executor;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The thread's name.
pub const THREAD: &str = "alpheus-tools";
/// Set while the reader thread runs: one job at a time across opens.
static TOOLS_RUNNING: AtomicBool = AtomicBool::new(false);

/// Clears TOOLS_RUNNING however the job ends.
struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        TOOLS_RUNNING.store(false, Ordering::Release);
    }
}

/// Starts `job` on its own thread; `deliver` gets each event, the last one after the slot is free
/// (a delivery that starts the next job never finds it taken). Err(WouldBlock) while a job runs,
/// and Err if the thread cannot start (nothing is then running). A panic is caught: one
/// `tools read failed` note, and a last event (a failed choices read, an ended states read).
pub fn spawn_job(
    job: Job,
    exec: Arc<dyn Executor>,
    preempt: Arc<AtomicBool>,
    mut deliver: impl FnMut(JobEvent) + Send + 'static,
) -> io::Result<()> {
    if TOOLS_RUNNING.swap(true, Ordering::AcqRel) {
        return Err(io::Error::new(io::ErrorKind::WouldBlock, "a tools read is still running"));
    }
    let running = Running;
    std::thread::Builder::new().name(THREAD.into()).spawn(move || {
        let on_panic = match &job {
            Job::States(..) => JobEvent::StatesDone { unread: Vec::new(), counts: Counts::default() },
            Job::Choices { entry, token, .. } | Job::Folder { entry, token, .. } => {
                JobEvent::Choices { entry: *entry, token: *token, lines: Vec::new(), failed: true }
            }
        };
        let last =
            catch_unwind(AssertUnwindSafe(|| run_job(job, exec.as_ref(), &preempt, &mut deliver, &mut |m| log(m)))).unwrap_or_else(|_| {
                // Fixed words: a payload can quote what was read.
                log("tools read failed");
                on_panic
            });
        // Freed before the last delivery, as the scan's: a reopen racing it must find the slot free.
        drop(running);
        deliver(last);
    })?;
    Ok(())
}
