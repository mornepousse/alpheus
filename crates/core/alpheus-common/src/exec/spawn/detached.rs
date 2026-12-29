//! The detached starts of `SystemExecutor`: with an environment, with a standard input.

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::pre_exec::detach;
use crate::exec::error::ExecError;
use crate::exec::executor::MAX_INPUT;
use crate::exec::system::{env_ok, io_err};

/// `spawn_detached` with `env` added to the inherited environment.
pub(in crate::exec) fn spawn_detached_with_env(prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<u32, ExecError> {
    if !env_ok(env) || unset.iter().any(|k| k.is_empty() || k.contains(['=', '\0'])) {
        return Err(ExecError::Io("invalid environment variable".into()));
    }
    let mut command = detached_command(prog, args, Stdio::null());
    for k in unset {
        command.env_remove(k);
    }
    let mut intermediate = command.envs(env.iter().copied()).spawn().map_err(io_err)?;
    let pid = intermediate.id();
    let _ = intermediate.wait();
    Ok(pid)
}

/// `spawn_detached`'s command: standard input as given, output and errors nulled, the intermediate's
/// own process group, then `detach` in the child (double fork, own session).
pub(in crate::exec) fn detached_command(prog: &str, args: &[&str], stdin: Stdio) -> Command {
    let mut command = Command::new(prog);
    command
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // The intermediate's own process group (it only lives long enough
        // to fork again and exit; the grandchild's protection is its own
        // session instead, via setsid in `detach`).
        .process_group(0);
    // SAFETY: `detach` runs in the child between fork and exec and only
    // makes async-signal-safe calls (sigprocmask, fork, setsid, _exit).
    unsafe { command.pre_exec(detach) };
    command
}

/// `spawn_detached` with a standard input: a pipe, its read end inherited by the grandchild across
/// the double fork; the parts written once the program is started (the pipe holds them all,
/// MAX_INPUT being one page), then the write end dropped: the program's end of file.
pub(in crate::exec) fn spawn_detached_with_input(prog: &str, args: &[&str], input: &[&[u8]]) -> Result<u32, ExecError> {
    let total: usize = input.iter().map(|p| p.len()).sum();
    if total > MAX_INPUT {
        return Err(ExecError::Io(format!("standard input of {total} bytes refused (at most {MAX_INPUT})")));
    }
    let mut intermediate = detached_command(prog, args, Stdio::piped()).spawn().map_err(io_err)?;
    let pid = intermediate.id();
    let written = match intermediate.stdin.take() {
        Some(mut stdin) => input.iter().try_for_each(|part| stdin.write_all(part)),
        None => Ok(()),
    };
    let _ = intermediate.wait();
    written.map_err(|e| ExecError::Io(e.to_string()))?;
    Ok(pid)
}
