//! `FakeChild`, one child of the fake's `spawn_watched`: what it was started with and what was done to it.
//! The fake's start of one is here too, since it writes the child's private state.

use super::{ExitFds, FakeExecutor, line};
use crate::exec::error::ExecError;
use crate::exec::watched::Watched;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One child of the fake's `spawn_watched`: what it was started with, and what was done to it. The
/// test ends it; nothing runs.
#[derive(Clone, Default)]
pub struct FakeChild(Arc<Mutex<FakeChildState>>);

#[derive(Default)]
struct FakeChildState {
    line: String,
    stdout: Option<PathBuf>,
    ended: Option<Option<i32>>,
    on_interrupt: Option<Option<i32>>,
    interrupts: usize,
    terminates: usize,
    pauses: usize,
    resumes: usize,
    waits: Vec<Duration>,
    dropped: bool,
    released: bool,
    exit_fd: bool,
    pid: Option<u32>,
}

/// The handle `spawn_watched` returns: a `FakeChild` seen from its owner.
pub(super) struct FakeWatched(FakeChild);

impl FakeChild {
    /// "prog arg1 arg2", as started.
    pub fn line(&self) -> String {
        self.0.lock().unwrap().line.clone()
    }

    /// The file its standard output went to.
    pub fn stdout(&self) -> Option<PathBuf> {
        self.0.lock().unwrap().stdout.clone()
    }

    /// The program ends: `code`, None for a signal.
    pub fn end(&self, code: Option<i32>) {
        self.0.lock().unwrap().ended = Some(code);
    }

    /// How many interrupts reached it while it ran.
    pub fn interrupts(&self) -> usize {
        self.0.lock().unwrap().interrupts
    }

    /// How many terminations reached it while it ran.
    pub fn terminates(&self) -> usize {
        self.0.lock().unwrap().terminates
    }

    /// How many pauses reached it while it ran.
    pub fn pauses(&self) -> usize {
        self.0.lock().unwrap().pauses
    }

    /// How many resumes reached it while it ran.
    pub fn resumes(&self) -> usize {
        self.0.lock().unwrap().resumes
    }

    /// The limit of each `wait_exit`, in order.
    pub fn waits(&self) -> Vec<Duration> {
        self.0.lock().unwrap().waits.clone()
    }

    /// Whether its owner dropped it while it still ran without releasing it (the real one is then
    /// killed).
    pub fn killed(&self) -> bool {
        let s = self.0.lock().unwrap();
        s.dropped && s.ended.is_none() && !s.released
    }

    /// The process id it reports (`Watched::pid`), none until the test gives one.
    pub fn set_pid(&self, pid: u32) {
        self.0.lock().unwrap().pid = Some(pid);
    }

    /// Whether its owner let it run on (`Watched::release`).
    pub fn released(&self) -> bool {
        self.0.lock().unwrap().released
    }
}

impl Watched for FakeWatched {
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd> {
        if !self.0.0.lock().unwrap().exit_fd {
            return None;
        }
        silent_fd()
    }

    fn try_exit(&mut self) -> Option<Option<i32>> {
        self.0.0.lock().unwrap().ended
    }

    fn interrupt(&mut self) -> bool {
        let mut s = self.0.0.lock().unwrap();
        if s.ended.is_some() {
            return false;
        }
        s.interrupts += 1;
        if let Some(code) = s.on_interrupt {
            s.ended = Some(code);
        }
        true
    }

    fn terminate(&mut self) -> bool {
        let mut s = self.0.0.lock().unwrap();
        if s.ended.is_some() {
            return false;
        }
        s.terminates += 1;
        true
    }

    fn pause(&mut self) -> bool {
        let mut s = self.0.0.lock().unwrap();
        if s.ended.is_some() {
            return false;
        }
        s.pauses += 1;
        true
    }

    fn resume(&mut self) -> bool {
        let mut s = self.0.0.lock().unwrap();
        if s.ended.is_some() {
            return false;
        }
        s.resumes += 1;
        true
    }

    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>> {
        let mut s = self.0.0.lock().unwrap();
        s.waits.push(limit);
        s.ended
    }

    fn pid(&self) -> Option<u32> {
        self.0.0.lock().unwrap().pid
    }

    fn release(self: Box<Self>) {
        self.0.0.lock().unwrap().released = true;
    }
}

impl Drop for FakeWatched {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().dropped = true;
    }
}

impl FakeExecutor {
    /// The one start of a fake watched program.
    pub(super) fn start_watched(&self, prog: &str, args: &[&str], stdout: Option<&Path>) -> Result<FakeWatched, ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        let on_interrupt = match self.watched.lock().unwrap().get(prog).cloned() {
            Some(Ok(on_interrupt)) => on_interrupt,
            Some(Err(e)) => return Err(e),
            None => return Err(ExecError::NotFound),
        };
        let child = FakeChild::default();
        {
            let mut s = child.0.lock().unwrap();
            s.line = l;
            s.stdout = stdout.map(Path::to_path_buf);
            s.on_interrupt = on_interrupt;
            s.exit_fd = *self.exit_fds.lock().unwrap() == ExitFds::Silent;
        }
        self.children.lock().unwrap().push(child.clone());
        Ok(FakeWatched(child))
    }
}

/// A descriptor that is never readable: an eventfd nobody writes.
fn silent_fd() -> Option<std::os::fd::OwnedFd> {
    // SAFETY: eventfd(2) returns a fresh descriptor, owned here; it is never written, so never readable.
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC) };
    // SAFETY: `fd` is valid and owned by nobody else.
    (fd >= 0).then(|| unsafe { std::os::fd::FromRawFd::from_raw_fd(fd) })
}
