//! Injectable command executor: the ONLY point through which alpheus
//! launches a system tool. Tests inject `fake::FakeExecutor`, never the real one.
//!
//! Never:
//! - launch a tool anywhere else: this is the one point, so a test can replace it and no code path
//!   can reach a real program by accident (CONTRIBUTING.md's list of session tools);
//! - block in the daemon: `run` waits, and the daemon's wrapper refuses it outright
//!   (`the_only_system_executor_is_wrapped_in_non_blocking`, in the daemon's guardrails);
//! - write more than one page to a program's standard input (`MAX_INPUT`), so a write never waits
//!   for the program to read (a payload that needs more goes through a file: `run_with_stdin_file`).
//! - hand a watched program more than a page of input through a pipe (`spawn_watched_with_input`): a
//!   longer text goes through a private file (`WatchedInput::File`);
//! - write to a fed program (`spawn_fed`) except a line at a time that fits one pipe write, and never
//!   wait for it (`a_full_pipe_is_refused_not_waited`);
//! - signal a program it did not start, or one already reaped: a watched program (`spawn_watched`) is
//!   interrupted, terminated, paused or resumed through its own process group (by its pid if it left
//!   that group) only while it is still our unreaped child (`an_interrupt_is_never_sent_to_a_reaped_pid`,
//!   `pause_and_resume_are_never_sent_to_a_reaped_pid`).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/shield.md and
//! docs/features/quick-settings.md (what runs through it), docs/decisions.md ("An external capture tool
//! runs as a watched child of the daemon").

use std::io::Read;
use std::time::Duration;
#[cfg(test)]
use std::{os::unix::process::CommandExt, process::Command, sync::Arc, time::Instant};

pub mod fake;

mod capture;
mod fed;
mod system;
mod watched;
#[cfg(test)]
use capture::{Cutter, cut_at, ended, readable};
pub use system::SystemExecutor;
pub(crate) use system::env_ok;
#[cfg(test)]
use system::*;

/// Result of a command run to completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Exit code; `None` if the command was killed by a signal.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    /// Success (code 0) with this standard output.
    pub fn ok(stdout: &str) -> Self {
        Output { code: Some(0), stdout: stdout.to_string(), stderr: String::new() }
    }

    /// Failure with this code and this error message.
    pub fn fail(code: i32, stderr: &str) -> Self {
        Output { code: Some(code), stdout: String::new(), stderr: stderr.to_string() }
    }

    pub fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// Failure that happened before getting any output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    /// Program missing from PATH.
    NotFound,
    /// Timeout exceeded: the command was killed.
    Timeout,
    /// Any other I/O error.
    Io(String),
}

/// Standard output of a long-running command (e.g. `pw-dump -m`), read as a
/// stream. Dropping it kills the command's process group and reaps it.
pub type Stream = Box<dyn Read + Send>;

/// What `capture` reads at most, and for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureLimits {
    /// Counted from the spawn: past it, the command's group is killed.
    pub deadline: Duration,
    /// Bytes of standard output kept at most; one more and reading stops.
    pub max_bytes: usize,
    /// Lines kept at most; anything after the last of them and reading stops.
    pub max_lines: usize,
}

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

/// A command's standard output read by `capture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// As read, cut at the caps: a capped or timed out read may end in the middle of a line.
    pub stdout: Vec<u8>,
    pub end: CaptureEnd,
}

/// The most bytes `spawn_with_input` writes, all parts together: one page (4,096 bytes), which every
/// pipe holds whatever its size, so the write never waits for the program to read.
pub const MAX_INPUT: usize = 4096;

/// The longest line a fed program may answer with; past it the answers are refused (`Replies::TooLong`).
pub const MAX_REPLY: usize = 4096;

pub trait Executor: Send + Sync {
    /// Launches `prog args…`, waits for it to finish (bounded delay), captures the outputs.
    fn run(&self, prog: &str, args: &[&str]) -> Result<Output, ExecError>;
    /// `run`, with `limit` as the bound of this one command instead of the executor's own (a
    /// connection that legitimately takes seconds). An executor with no bound of its own ignores it.
    fn run_within(&self, prog: &str, args: &[&str], limit: Duration) -> Result<Output, ExecError> {
        let _ = limit;
        self.run(prog, args)
    }
    /// Launches `prog args…` without waiting (e.g. a lock screen, or whatever a
    /// click's `[actions]`/`[workspaces]` command runs), outputs discarded.
    /// Fully detached (double fork): the launched program is never our
    /// child, so it is never reachable through `kill_running` and outlives
    /// alpheus restarting or shutting down (e.g. a lock screen must keep
    /// running). No thread lives for as long as the program does, however
    /// long that is.
    fn spawn(&self, prog: &str, args: &[&str]) -> Result<(), ExecError>;

    /// `spawn`, with `input`'s parts written in order to the program's standard input, which is then
    /// closed: a secret handed to a program this way (the Wi-Fi password, `nmcli --ask`) is never on
    /// its command line, never through a shell. The parts are written straight from the caller's
    /// memory, never joined into a copy. More than MAX_INPUT bytes in all: refused before anything
    /// starts. An `Io` error may also come once the program started (it exited, or closed its
    /// input, before reading it all): the program was launched, so the caller never runs it again
    /// for that error.
    fn spawn_with_input(&self, prog: &str, args: &[&str], input: &[&[u8]]) -> Result<(), ExecError>;

    /// Runs `prog args…` with the standard input read from the file `file`, its output discarded, and
    /// waits at most `limit` for the program's own exit (a program that forks and leaves a child
    /// behind, as `wl-copy` does to hold the clipboard, is done when its foreground ends). For a
    /// payload `spawn_with_input`'s page cannot carry: a screenshot sent to the clipboard program. The
    /// file is read through a descriptor opened here, so no pipe can fill. Returns the exit code
    /// (`None`: ended by a signal); `Timeout` kills the program (only it, never what it left behind);
    /// a file that cannot be opened is an `Io` error and starts nothing. Blocks: only on a worker
    /// thread, never the event loop. Not supported by default.
    ///
    /// The program is not registered in `Running`, so `kill_running` at shutdown does not reach it;
    /// what bounds it is `limit`, at which only the direct child is killed (not its process group).
    fn run_with_stdin_file(
        &self,
        _prog: &str,
        _args: &[&str],
        _file: &std::path::Path,
        _limit: Duration,
    ) -> Result<Option<i32>, ExecError> {
        Err(ExecError::Io("standard input from a file is not supported".into()))
    }

    /// `spawn` (detached, double fork, own session, stdio nulled, never registered in `Running`), with
    /// each `(name, value)` added to the inherited environment and each name of `unset` removed from
    /// it first (so `env` wins for a name in both). Refused before anything starts
    /// (`Io("invalid environment variable")`) when a name is empty or holds `=` or NUL, or a value
    /// holds NUL.
    fn spawn_with_env(&self, prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<(), ExecError>;
    /// Launches `prog args…` for as long as its output is read: standard
    /// output piped, standard error discarded, its own process group, and
    /// killed (SIGTERM) if the THREAD that launched it ends (prctl
    /// PR_SET_PDEATHSIG) — even when nothing runs any `Drop` (SIGKILL).
    /// PDEATHSIG covers the command itself, not its children: normal
    /// cleanup (`Drop`, `kill_running`) kills the whole group instead.
    /// Dropping the returned stream kills the group and reaps the child.
    fn stream(&self, prog: &str, args: &[&str]) -> Result<Stream, ExecError>;
    /// Launches `prog args…` and reads its standard output until it ends, `limits.deadline` passes
    /// (counted from the spawn) or a cap is passed. Standard input and error `/dev/null`, the
    /// caller's environment as is (no `LC_ALL`: what it prints is shown, not parsed), its own process
    /// group, killed if the launching thread dies (PDEATHSIG). Whatever the end, the group is then
    /// killed (SIGKILL) and the command reaped: nothing it started outlives the read. Blocks for up to
    /// the deadline: never on the event loop (only the launcher's scan thread calls it, a guardrail).
    fn capture(&self, prog: &str, args: &[&str], limits: CaptureLimits) -> Result<Captured, ExecError>;
    /// Launches `prog args…` and waits for it, with no bound, its standard input, output and error
    /// all `/dev/null` (so nothing it writes can ever fail, and a privileged helper that outlives
    /// whoever waits is never cut by a closed pipe), its own process group, killed if the launching
    /// thread dies (PDEATHSIG). Returns its exit code (`None`: ended by a signal). Registered with
    /// `stop_running`, which kills the group of a command it can still reach. Blocks: never on the
    /// event loop.
    fn run_silent(&self, prog: &str, args: &[&str]) -> Result<Option<i32>, ExecError>;
    /// Kills the commands of `run_silent`, `capture` and `stream` still in progress and refuses new
    /// ones (the daemon at shutdown). A privileged command that cannot be signalled is left to end.
    /// The fakes do nothing.
    fn stop_running(&self) {}

    /// Launches `prog args…` as our own child, for as long as it chooses to run (an annotation
    /// editor, a screen recorder), and returns it without waiting: its end is told by a descriptor
    /// the caller's event loop watches (`Watched::exit_fd`), so no thread and no timer wait for it.
    /// Standard input `/dev/null`; standard output to the file `stdout` (created owner-only when
    /// missing, emptied first, never through a link) or `/dev/null`; standard error `/dev/null`; the
    /// caller's environment as is (a program with a window needs the user's locale); its own process
    /// group; SIGINT when the launching thread dies (PDEATHSIG), so a recorder finishes its file
    /// rather than run on with nobody to stop it. Not registered in `Running`: `stop_running` does
    /// not reach it, its owner ends it (a recorder deserves SIGINT and time to finish its file, not
    /// SIGKILL). Refused once `stop_running` was called. Not supported by default.
    fn spawn_watched(&self, _prog: &str, _args: &[&str], _stdout: Option<&std::path::Path>) -> Result<Box<dyn Watched>, ExecError> {
        Err(ExecError::Io("watched programs are not supported".into()))
    }

    /// `spawn_watched` with a standard input: the bytes (at most `MAX_INPUT`, written once the
    /// program runs, then the end of file) or a private file (opened read-only, never through a
    /// link). More than a page, or a file that cannot be opened: refused, nothing started. A write
    /// error after the start is ignored: the program's end judges it. Not supported by default.
    fn spawn_watched_with_input(
        &self,
        _prog: &str,
        _args: &[&str],
        _input: WatchedInput<'_>,
        _stdout: Option<&std::path::Path>,
    ) -> Result<Box<dyn Watched>, ExecError> {
        Err(ExecError::Io("watched programs are not supported".into()))
    }

    /// `spawn_watched` with a standard input and a standard output kept as pipes, for a program that
    /// is fed a line at a time and answers a line at a time (`Fed`). Both parent ends are
    /// non-blocking and close-on-exec; standard error `/dev/null`; as `spawn_watched` otherwise
    /// (PDEATHSIG, own group). Refused once `stop_running` was called. Not supported by default.
    fn spawn_fed(&self, _prog: &str, _args: &[&str]) -> Result<Box<dyn Fed>, ExecError> {
        Err(ExecError::Io("watched programs are not supported".into()))
    }

    /// `spawn_watched` for a program that must outlive its launcher: no PDEATHSIG (it is not
    /// interrupted when the launching thread, or the daemon, ends), standard output `/dev/null`.
    /// For the scheduled shutdown's power off command, which may end the session before it returns
    /// and must never be cut short by it. Its owner lets it run on (`Watched::release`) rather than
    /// drop it. Same refusal once `stop_running` was called. Not supported by default.
    fn spawn_watched_free(&self, _prog: &str, _args: &[&str]) -> Result<Box<dyn Watched>, ExecError> {
        Err(ExecError::Io("watched programs are not supported".into()))
    }
}

/// What a watched program reads on its standard input (`Executor::spawn_watched_with_input`).
#[derive(Debug, Clone, Copy)]
pub enum WatchedInput<'a> {
    /// Up to `MAX_INPUT` bytes, written to a pipe that is then closed.
    Bytes(&'a [u8]),
    /// A private file, opened read-only and never through a link.
    File(&'a std::path::Path),
}

/// What `Fed::replies` found at the program's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replies {
    /// Nothing more for now (a partial line is kept).
    Open,
    /// The program closed its output.
    Closed,
    /// A line passed `MAX_REPLY` without a break; nothing more is read.
    TooLong,
}

/// A watched program fed one line at a time (`Executor::spawn_fed`). Dropping it closes both pipes,
/// then kills its group and reaps it, as a `Watched` does.
pub trait Fed: Watched {
    /// One `write` of `line` and a break. Refused with nothing written when `line` is `MAX_INPUT`
    /// bytes or more (line and break then fit one page, so the write is whole or nothing), holds a
    /// break, or comes after `close_input`. A pipe that cannot take it now (`EAGAIN`), a closed
    /// reader (`EPIPE`) or any other error: `Err`, never a wait, never a retry.
    fn send(&mut self, line: &[u8]) -> Result<(), ExecError>;
    /// Closes the parent's end: the program sees the end of its input. Idempotent.
    fn close_input(&mut self);
    /// A duplicate of the output pipe's read end, for an event loop (readable: answers or the end);
    /// None for the fakes.
    fn reply_fd(&self) -> Option<std::os::fd::OwnedFd>;
    /// Reads what is there without waiting and appends each complete line (break removed, lossy
    /// UTF-8); a partial line is kept for the next call. A final line left unterminated at the end of
    /// the output is dropped, never delivered: an engine must end each answer with a newline.
    fn replies(&mut self, lines: &mut Vec<String>) -> Replies;
}

/// A program started by `spawn_watched`. It is our child until it is reaped here, so its pid, which
/// is also its process group's, cannot be reused while this lives: a signal sent through it never
/// reaches a stranger. Dropping it while the program runs kills the program's group (SIGKILL) and
/// reaps it, unless it was released (`release`).
pub trait Watched: Send {
    /// A descriptor that turns readable once the program has ended (a duplicate of its pidfd), for an
    /// event loop to watch; None where there is none (the fakes).
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd>;
    /// Its end once it has ended: `Some(code)`, the code None when a signal ended it; None while it
    /// runs. The first call that sees the end reaps it; the later ones give the same answer.
    fn try_exit(&mut self) -> Option<Option<i32>>;
    /// Sends SIGINT to the program's own process group (the program and what it started, never
    /// another group), then SIGCONT, so a paused program acts on it. False when it has already
    /// ended: nothing is sent.
    fn interrupt(&mut self) -> bool;
    /// Sends SIGTERM to the program's own process group, then SIGCONT, as `interrupt` does with
    /// SIGINT: asks it to end, paused or not. False when it has already ended: nothing is sent.
    fn terminate(&mut self) -> bool;
    /// Sends SIGSTOP to the program's own process group (it keeps its place, say a sentence being
    /// played). `interrupt` and `terminate` wake it to end it, and a drop's SIGKILL needs no waking.
    /// False when it has already ended: nothing is sent.
    fn pause(&mut self) -> bool;
    /// Sends SIGCONT to the program's own process group: it runs on from where `pause` stopped it.
    /// False when it has already ended: nothing is sent.
    fn resume(&mut self) -> bool;
    /// Waits at most `limit` for the program's end (on its descriptor: no busy loop), then answers
    /// as `try_exit`. Blocks: only where blocking is the point (the daemon's shutdown).
    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>>;
    /// The program's process id while it is our child (not yet reaped); None for the fakes that
    /// give none. It is also its process group's: what a compositor's window `pid` is compared to.
    fn pid(&self) -> Option<u32> {
        None
    }
    /// Lets the program run on with nobody watching: the handle goes without the kill a drop sends.
    /// For the daemon's shutdown, once a recorder it interrupted has had its time and may still be
    /// finishing its file: a kill would leave the file unplayable. The program is not reaped here; it
    /// stays our child until it ends or we exit. Releasing a paused program leaves it stopped: resume
    /// it first if it must run on.
    fn release(self: Box<Self>);
}
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod tests;
