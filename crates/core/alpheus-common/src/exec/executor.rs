//! `Executor`, the one point through which a program is started, and the most it writes to one.

use super::argv::{Argv, ArgvError};
use super::captured::Captured;
use super::captured::limits::CaptureLimits;
use super::error::ExecError;
use super::output::Output;
use super::stream::Stream;
use super::watched::Watched;
use std::time::Duration;

/// The most bytes `spawn_with_input` writes, all parts together: one page (4,096 bytes), which every
/// pipe holds whatever its size, so the write never waits for the program to read.
pub const MAX_INPUT: usize = 4096;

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

    /// `spawn` of a whole command line, the program first.
    fn spawn_argv(&self, argv: &Argv) -> Result<(), ExecError> {
        argv.with(|program, args| self.spawn(program, args))
    }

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

    /// `spawn_watched` for a program that must outlive its launcher: no PDEATHSIG (it is not
    /// interrupted when the launching thread, or the daemon, ends), standard output `/dev/null`.
    /// For the scheduled shutdown's power off command, which may end the session before it returns
    /// and must never be cut short by it. Its owner lets it run on (`Watched::release`) rather than
    /// drop it. Same refusal once `stop_running` was called. Not supported by default.
    fn spawn_watched_free(&self, _prog: &str, _args: &[&str]) -> Result<Box<dyn Watched>, ExecError> {
        Err(ExecError::Io("watched programs are not supported".into()))
    }
}

/// `spawn_argv` of a command built at run time (`Argv::new`, `substitute`): one that is refused is
/// a start that failed.
pub fn spawn_checked(exec: &dyn Executor, command: Result<Argv, ArgvError>) -> Result<(), ExecError> {
    command.map_err(ExecError::from).and_then(|argv| exec.spawn_argv(&argv))
}
