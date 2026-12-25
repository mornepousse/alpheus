//! Where a program the user asked for is started: in its own systemd scope, or bare.
//!
//! The scope is `systemd-run --user --scope`; bare is when systemd's user manager is not
//! reachable. Shared by the daemon (the launcher, the hooks, the
//! session rows) and the control center's Power tab, whose locker must outlive a daemon restart.
//!
//! See: docs/decisions.md ("Everything a built-in spawns runs in its own scope").

use crate::exec::error::ExecError;
use crate::exec::executor::Executor;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const SYSTEMD_RUN: [&str; 6] = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spawner {
    SystemdScope,
    Detached,
}

/// Decided once per open: SystemdScope iff "<runtime_dir>/systemd/private" exists.
pub fn spawner(runtime_dir: &Path) -> Spawner {
    if runtime_dir.join("systemd/private").exists() { Spawner::SystemdScope } else { Spawner::Detached }
}

/// SystemdScope → SYSTEMD_RUN + argv; Detached → argv.
pub fn wrap(spawner: Spawner, argv: Vec<String>) -> Vec<String> {
    match spawner {
        Spawner::SystemdScope => SYSTEMD_RUN.iter().map(|s| s.to_string()).chain(argv).collect(),
        Spawner::Detached => argv,
    }
}

/// A program for the user, started detached: in its own scope when `runtime_dir` has systemd's
/// private socket, bare otherwise or when `systemd-run` itself is missing. The program is looked up on
/// `path_dirs` first (`systemd-run` starts detached and would hide a missing one: NotFound, nothing
/// spawned). Other failures are the executor's, as they are.
///
/// A scope that systemd's manager then refuses (a stale socket) is not seen: accepted, rare, as for
/// the launcher (docs/decisions.md, "Everything a built-in spawns runs in its own scope").
pub fn spawn_scoped(exec: &dyn Executor, runtime_dir: &Path, path_dirs: &[PathBuf], argv: &[String]) -> Result<(), ExecError> {
    let program = argv.first().map_or("", String::as_str);
    if !has_program(path_dirs, program) {
        return Err(ExecError::NotFound);
    }
    let spawner = spawner(runtime_dir);
    match spawn(exec, &wrap(spawner, argv.to_vec())) {
        // `systemd-run` itself is missing: run bare.
        Err(ExecError::NotFound) if spawner == Spawner::SystemdScope => spawn(exec, argv),
        other => other,
    }
}

fn spawn(exec: &dyn Executor, argv: &[String]) -> Result<(), ExecError> {
    let Some((prog, args)) = argv.split_first() else { return Err(ExecError::Io("empty command".into())) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn(prog, &args)
}

/// A regular file the caller can actually execute, checked with `access(2)` rather than the
/// mode bits: a mode bit set for some other category (or a root-owned file whose only exec bit
/// belongs to its owner) does not mean this process can run it.
pub fn is_executable_file(p: &Path) -> bool {
    if !fs::metadata(p).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return false };
    // SAFETY: `c` is a valid NUL-terminated string for the lifetime of this call; access(2)
    // only reads it and does not retain the pointer.
    unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
}

/// Absolute path: an executable regular file; bare name: executable in one of `path_dirs`.
pub fn has_program(path_dirs: &[PathBuf], program: &str) -> bool {
    if program.starts_with('/') {
        return is_executable_file(Path::new(program));
    }
    !program.is_empty() && !program.contains('/') && path_dirs.iter().any(|d| is_executable_file(&d.join(program)))
}
