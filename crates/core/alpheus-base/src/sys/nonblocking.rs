//! The daemon's only executor: a wrapper that refuses the one call that blocks.
//!
//! `Executor::run` waits for the command it starts, up to two seconds. On the event loop that
//! would freeze every bar on every screen, and nothing in the daemon needs it: a click `spawn`s,
//! the sound source `stream`s on its own thread. So this wrapper answers an error without even
//! trying, and logs which program asked. `capture` blocks too, up to its own deadline, and
//! `run_silent` waits: both are delegated, because the only callers are the launcher's scan thread
//! and the Shield's worker, each on a thread of its own.
//!
//! Never:
//! - be bypassed: `the_only_system_executor_is_wrapped_in_non_blocking` checks that the one system
//!   executor the daemon builds is built inside `NonBlocking(…)`;
//! - let a second command stream: `the_only_stream_is_pw_dump_monitor` pins the one `stream` call,
//!   the sound source's `pw-dump`;
//! - let anything but those two runners capture, or either of them through a shell
//!   (`only_the_runners_capture_and_never_through_a_shell`);
//! - start a command with an environment anywhere but the hooks
//!   (`spawn_with_env_only_runs_hooks`).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/hooks.md,
//! docs/features/launcher.md (the scan thread), docs/features/shield.md (the worker).

use crate::log::write as log;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::limits::CaptureLimits;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::output::Output;
use alpheus_common::exec::stream::Stream;
use alpheus_common::exec::watched::Watched;

pub const REFUSED: &str = "Executor::run refused: it blocks, and the daemon must never block its event loop";

pub struct NonBlocking<E: Executor>(pub E);

impl<E: Executor> Executor for NonBlocking<E> {
    fn run(&self, _prog: &str, _args: &[&str]) -> Result<Output, ExecError> {
        log(REFUSED);
        Err(ExecError::Io(REFUSED.into()))
    }

    fn spawn(&self, prog: &str, args: &[&str]) -> Result<(), ExecError> {
        self.0.spawn(prog, args)
    }

    fn spawn_with_input(&self, prog: &str, args: &[&str], input: &[&[u8]]) -> Result<(), ExecError> {
        self.0.spawn_with_input(prog, args, input)
    }

    fn run_with_stdin_file(
        &self,
        prog: &str,
        args: &[&str],
        file: &std::path::Path,
        limit: std::time::Duration,
    ) -> Result<Option<i32>, ExecError> {
        self.0.run_with_stdin_file(prog, args, file, limit)
    }

    fn spawn_with_env(&self, prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<(), ExecError> {
        self.0.spawn_with_env(prog, args, env, unset)
    }

    fn stream(&self, prog: &str, args: &[&str]) -> Result<Stream, ExecError> {
        self.0.stream(prog, args)
    }

    fn capture(&self, prog: &str, args: &[&str], limits: CaptureLimits) -> Result<Captured, ExecError> {
        self.0.capture(prog, args, limits)
    }

    fn run_silent(&self, prog: &str, args: &[&str]) -> Result<Option<i32>, ExecError> {
        self.0.run_silent(prog, args)
    }

    fn stop_running(&self) {
        self.0.stop_running();
    }

    // Starts and returns at once: its end is watched by the loop, never waited for.
    fn spawn_watched(&self, prog: &str, args: &[&str], stdout: Option<&std::path::Path>) -> Result<Box<dyn Watched>, ExecError> {
        self.0.spawn_watched(prog, args, stdout)
    }

    fn spawn_watched_free(&self, prog: &str, args: &[&str]) -> Result<Box<dyn Watched>, ExecError> {
        self.0.spawn_watched_free(prog, args)
    }
}
