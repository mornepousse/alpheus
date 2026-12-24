//! `BResult`, what a backend answers, and the commands run for one through the executor.

use crate::backends::error::BackendError;
use crate::exec::error::ExecError;
use crate::exec::executor::Executor;

pub type BResult<T> = Result<T, BackendError>;

pub(super) fn exec_error(tool: &str, e: ExecError) -> BackendError {
    match e {
        ExecError::NotFound => BackendError::Missing { tool: tool.to_string() },
        ExecError::Timeout => BackendError::Timeout { tool: tool.to_string() },
        ExecError::Io(msg) => BackendError::Failed { tool: tool.to_string(), code: None, stderr: msg },
    }
}

/// Runs a command; anything short of a success becomes a BackendError.
pub(crate) fn run_ok(exec: &dyn Executor, prog: &str, args: &[&str]) -> BResult<String> {
    checked(prog, exec.run(prog, args))
}

/// What `run_ok` makes of an answer.
pub(crate) fn checked(prog: &str, answer: Result<crate::exec::output::Output, ExecError>) -> BResult<String> {
    match answer {
        Ok(out) if out.success() => Ok(out.stdout),
        Ok(out) => Err(BackendError::Failed { tool: prog.to_string(), code: out.code, stderr: out.stderr }),
        Err(e) => Err(exec_error(prog, e)),
    }
}

/// Launches without waiting (the user's session commands: lock, log out, reboot, power off).
pub(crate) fn spawn_ok(exec: &dyn Executor, prog: &str, args: &[&str]) -> BResult<()> {
    exec.spawn(prog, args).map_err(|e| exec_error(prog, e))
}
