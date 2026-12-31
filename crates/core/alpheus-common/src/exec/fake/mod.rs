//! Fake executor for tests: programmed responses, logged calls. An
//! unprogrammed command replies "not found": a test can NEVER reach a real tool.
//!
//! Never:
//! - reach a real tool: an unprogrammed command answers "not found", so a test that forgets one
//!   fails instead of touching the machine (AGENTS.md: never call a session tool for real);
//! - forget a call: every one is recorded, which is how the tests assert what would have run.
//!
//! See: CONTRIBUTING.md (fakes), AGENTS.md ("Rules for agents"), docs/ARCHITECTURE.md ("Tests").

// The lint level covers the child modules too.
#![allow(clippy::unwrap_used, reason = "a test double: a poisoned lock means a test already panicked, and the next one should too")]

pub mod child;
pub mod env_call;

use crate::exec::captured::Captured;
use crate::exec::captured::end::CaptureEnd;
use crate::exec::captured::limits::CaptureLimits;
use crate::exec::error::ExecError;
use crate::exec::executor::Executor;
use crate::exec::output::Output;
use crate::exec::stream::Stream;
use crate::exec::watched::Watched;
use child::FakeChild;
use env_call::EnvCall;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// How the fake answers a `spawn_watched` of one program: started (ending with this code when
/// interrupted, or not by itself), or the error.
type WatchAnswer = Result<Option<Option<i32>>, ExecError>;

#[derive(Default)]
pub struct FakeExecutor {
    responses: Mutex<HashMap<String, Result<Output, ExecError>>>,
    streams: Mutex<HashMap<String, Result<Vec<u8>, ExecError>>>,
    captures: Mutex<HashMap<String, Result<Captured, ExecError>>>,
    calls: Mutex<Vec<String>>,
    stops: Mutex<usize>,
    inputs: Mutex<Vec<(String, Vec<u8>)>>,
    envs: Mutex<Vec<EnvCall>>,
    unsets: Mutex<Vec<Vec<String>>>,
    delay: Duration,
    limits: Mutex<Vec<(String, CaptureLimits)>>,
    /// Per program: how a `spawn_watched` of it answers (Ok: started, ending with this code on an
    /// interrupt, or not by itself).
    watched: Mutex<HashMap<String, WatchAnswer>>,
    children: Mutex<Vec<FakeChild>>,
    /// What the children's `exit_fd` answers; see `exit_fds`.
    exit_fds: Mutex<ExitFds>,
}

/// What a fake child's `exit_fd` answers.
#[derive(Default, Clone, Copy, PartialEq)]
enum ExitFds {
    /// None (a child with no exit descriptor).
    #[default]
    Absent,
    /// A descriptor that never becomes readable (an eventfd nobody writes).
    Silent,
}

impl FakeExecutor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every `run` and `capture` call takes `delay` (simulates a slow tool).
    pub fn with_delay(delay: Duration) -> Self {
        FakeExecutor { delay, ..Self::default() }
    }

    /// Programs the response to the exact command line "prog arg1 arg2".
    pub fn respond(&self, cmdline: &str, r: Result<Output, ExecError>) {
        self.responses.lock().unwrap().insert(cmdline.to_string(), r);
    }

    /// Shortcut: success with this standard output.
    pub fn ok(&self, cmdline: &str, stdout: &str) {
        self.respond(cmdline, Ok(Output::ok(stdout)));
    }

    /// Command lines received (run, spawn, stream and capture), in order.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// Each `spawn_with_input`'s line and its input, the parts joined (fake passwords only); a
    /// `run_with_stdin_file`'s too, with the file's content.
    pub fn inputs(&self) -> Vec<(String, Vec<u8>)> {
        self.inputs.lock().unwrap().clone()
    }

    /// Each `spawn_with_env`'s line and its variables, in order.
    pub fn envs(&self) -> Vec<EnvCall> {
        self.envs.lock().unwrap().clone()
    }

    /// Each `spawn_with_env`'s removed names, in order (parallel to `envs`).
    pub fn unsets(&self) -> Vec<Vec<String>> {
        self.unsets.lock().unwrap().clone()
    }

    /// How many times `stop_running` was called.
    pub fn stops(&self) -> usize {
        *self.stops.lock().unwrap()
    }

    /// Each `capture`'s line and the limits it was given, in order.
    pub fn limits(&self) -> Vec<(String, CaptureLimits)> {
        self.limits.lock().unwrap().clone()
    }

    /// The limits each `capture` was given, in order.
    pub fn capture_limits(&self) -> Vec<CaptureLimits> {
        self.limits.lock().unwrap().iter().map(|(_, l)| *l).collect()
    }

    /// Programs the output of the stream "prog arg1 arg2" (then its end).
    pub fn stream_ok(&self, cmdline: &str, output: &[u8]) {
        self.streams.lock().unwrap().insert(cmdline.to_string(), Ok(output.to_vec()));
    }

    /// Programs a failure to start the stream "prog arg1 arg2".
    pub fn stream_err(&self, cmdline: &str, e: ExecError) {
        self.streams.lock().unwrap().insert(cmdline.to_string(), Err(e));
    }

    /// Programs the capture of "prog arg1 arg2".
    pub fn capture_ok(&self, cmdline: &str, captured: Captured) {
        self.captures.lock().unwrap().insert(cmdline.to_string(), Ok(captured));
    }

    /// Programs a failure to start the capture of "prog arg1 arg2".
    pub fn capture_err(&self, cmdline: &str, e: ExecError) {
        self.captures.lock().unwrap().insert(cmdline.to_string(), Err(e));
    }

    /// Lets `spawn_watched` start the program `prog`, whatever its arguments (they hold temporary
    /// paths): the child runs until the test ends it (`FakeChild::end`), or until an interrupt when
    /// `on_interrupt` is the end it then comes to.
    pub fn watch_ok(&self, prog: &str, on_interrupt: Option<Option<i32>>) {
        self.watched.lock().unwrap().insert(prog.to_string(), Ok(on_interrupt));
    }

    /// Programs a failure to start the watched program `prog`.
    pub fn watch_err(&self, prog: &str, e: ExecError) {
        self.watched.lock().unwrap().insert(prog.to_string(), Err(e));
    }

    /// Gives the children a descriptor for `exit_fd` (never readable: the test ends a child with
    /// `FakeChild::end`), or none (`false`, the default: as a pidfd that could not be duplicated).
    pub fn exit_fds(&self, present: bool) {
        *self.exit_fds.lock().unwrap() = if present { ExitFds::Silent } else { ExitFds::Absent };
    }

    /// The children `spawn_watched` started, in order.
    pub fn children(&self) -> Vec<FakeChild> {
        self.children.lock().unwrap().clone()
    }
}

fn line(prog: &str, args: &[&str]) -> String {
    std::iter::once(prog).chain(args.iter().copied()).collect::<Vec<_>>().join(" ")
}

impl Executor for FakeExecutor {
    fn run(&self, prog: &str, args: &[&str]) -> Result<Output, ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        self.responses.lock().unwrap().get(&l).cloned().unwrap_or(Err(ExecError::NotFound))
    }

    fn spawn(&self, prog: &str, args: &[&str]) -> Result<(), ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        match self.responses.lock().unwrap().get(&l).cloned() {
            Some(Ok(_)) => Ok(()),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn spawn_with_input(&self, prog: &str, args: &[&str], input: &[&[u8]]) -> Result<(), ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        self.inputs.lock().unwrap().push((l.clone(), input.concat()));
        match self.responses.lock().unwrap().get(&l).cloned() {
            Some(Ok(_)) => Ok(()),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn run_with_stdin_file(&self, prog: &str, args: &[&str], file: &Path, _limit: Duration) -> Result<Option<i32>, ExecError> {
        let bytes = std::fs::read(file).map_err(|e| ExecError::Io(e.to_string()))?;
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        self.inputs.lock().unwrap().push((l.clone(), bytes));
        match self.responses.lock().unwrap().get(&l).cloned() {
            Some(Ok(output)) => Ok(output.code),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn spawn_with_env(&self, prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<(), ExecError> {
        if !crate::exec::system::env_ok(env) || unset.iter().any(|k| k.is_empty() || k.contains(['=', '\0'])) {
            return Err(ExecError::Io("invalid environment variable".into()));
        }
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        self.unsets.lock().unwrap().push(unset.iter().map(|k| k.to_string()).collect());
        self.envs.lock().unwrap().push((l.clone(), env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()));
        match self.responses.lock().unwrap().get(&l).cloned() {
            Some(Ok(_)) => Ok(()),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn stream(&self, prog: &str, args: &[&str]) -> Result<Stream, ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        match self.streams.lock().unwrap().get(&l).cloned() {
            Some(Ok(bytes)) => Ok(Box::new(std::io::Cursor::new(bytes))),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn capture(&self, prog: &str, args: &[&str], limits: CaptureLimits) -> Result<Captured, ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        self.limits.lock().unwrap().push((l.clone(), limits));
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        self.captures.lock().unwrap().get(&l).cloned().unwrap_or(Err(ExecError::NotFound))
    }

    /// Answers from the programmed captures: an `Exited` code is the code, anything else `None`.
    fn run_silent(&self, prog: &str, args: &[&str]) -> Result<Option<i32>, ExecError> {
        let l = line(prog, args);
        self.calls.lock().unwrap().push(l.clone());
        match self.captures.lock().unwrap().get(&l).cloned() {
            Some(Ok(c)) => Ok(match c.end {
                CaptureEnd::Exited(code) => code,
                _ => None,
            }),
            Some(Err(e)) => Err(e),
            None => Err(ExecError::NotFound),
        }
    }

    fn stop_running(&self) {
        *self.stops.lock().unwrap() += 1;
    }

    /// Answers as `watch_ok` or `watch_err` programmed the program; an unprogrammed one is not found.
    fn spawn_watched(&self, prog: &str, args: &[&str], stdout: Option<&Path>) -> Result<Box<dyn Watched>, ExecError> {
        Ok(Box::new(self.start_watched(prog, args, stdout)?))
    }

    /// As `spawn_watched` (programmed with `watch_ok` or `watch_err`), recorded the same way.
    fn spawn_watched_free(&self, prog: &str, args: &[&str]) -> Result<Box<dyn Watched>, ExecError> {
        self.spawn_watched(prog, args, None)
    }
}
