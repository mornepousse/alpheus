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
use alpheus_common::exec::scope::{has_program, spawn_in};
use std::path::PathBuf;

/// The scope words of a `RunContext`, under the path its callers name it by.
pub use alpheus_common::exec::scope::{SYSTEMD_RUN, Spawner, wrap};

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
    let mut bare = false;
    let going_bare = || {
        bare = true;
        log("systemd-run not found: launching detached");
    };
    spawn_in(ctx.exec, ctx.spawner, &argv, going_bare).map_err(|e| {
        // Any other failure wrapping in a scope: systemd-run itself is the
        // program that failed to run, not the app it was asked to start.
        failure(if ctx.spawner == Spawner::SystemdScope && !bare { "systemd-run" } else { &program }, e)
    })
}
