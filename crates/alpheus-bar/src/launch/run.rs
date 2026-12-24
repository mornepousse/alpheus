//! `RunContext`, what every feature that starts a program shares. That is the scope it starts in,
//! the context of a launch, the error text of a program that did not start; a feature that needs
//! more for its own activations holds it beside this context, in its own crate.
//!
//! Never: a program looked up late (a missing one is said before `systemd-run` hides it).
//! See: docs/decisions.md ("Everything a built-in spawns runs in its own scope")

use crate::input::actions::substitute;
use alpheus_base::log::write as log;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope::has_program;
use std::path::PathBuf;

/// A session command (Lock, Log out, the ⏻ menu's rows) starts through `spawn_scoped`: in its own
/// scope like a built-in, its program looked up first (docs/decisions.md, "Everything a built-in
/// spawns runs in its own scope").
pub use alpheus_common::exec::scope::{SYSTEMD_RUN, Spawner, spawn_scoped, spawner, wrap};

pub struct RunContext<'a> {
    pub exec: &'a dyn Executor,
    pub spawner: Spawner,
    /// The `$PATH` the caller read: a program is looked up there before it is started.
    pub path_dirs: &'a [PathBuf],
}

/// The `focus` template with {window} replaced by the selector (single pass, like actions::substitute).
pub fn focus_argv(template: &[String], selector: &str) -> Vec<String> {
    template.iter().map(|a| substitute(a, &[("{window}", selector)])).collect()
}

pub fn spawn(exec: &dyn Executor, argv: &[String]) -> Result<(), ExecError> {
    let Some((prog, args)) = argv.split_first() else { return Err(ExecError::Io("empty command".into())) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn(prog, &args)
}

pub fn failure(program: &str, e: ExecError) -> String {
    match e {
        ExecError::NotFound => format!("{program}: program not found"),
        ExecError::Timeout => format!("{program}: timed out"),
        ExecError::Io(m) => format!("{program}: {m}"),
    }
}

/// A program for the user: in its systemd scope, or bare when systemd-run
/// itself is missing. Looked up first (`argv[0]`, the terminal for
/// Terminal=true): `systemd-run` starts detached, so a program it cannot
/// find would fail after its caller's surface closed, silently (the
/// caller says so instead, and stays open).
pub fn launch(ctx: &RunContext, argv: Vec<String>) -> Result<(), String> {
    let program = argv.first().cloned().unwrap_or_default();
    if !has_program(ctx.path_dirs, &program) {
        return Err(failure(&program, ExecError::NotFound));
    }
    match spawn(ctx.exec, &wrap(ctx.spawner, argv.clone())) {
        Ok(()) => Ok(()),
        Err(ExecError::NotFound) if ctx.spawner == Spawner::SystemdScope => {
            log("systemd-run not found: launching detached");
            spawn(ctx.exec, &argv).map_err(|e| failure(&program, e))
        }
        // Any other failure wrapping in a scope: systemd-run itself is the
        // program that failed to run, not the app it was asked to start.
        Err(e) if ctx.spawner == Spawner::SystemdScope => Err(failure("systemd-run", e)),
        Err(e) => Err(failure(&program, e)),
    }
}
