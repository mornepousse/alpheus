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
use alpheus_common::exec::scope::{Spawner, has_program, spawn_in};
use std::path::PathBuf;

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
    let (bare, started) = spawn_in(ctx.exec, ctx.spawner, &argv);
    if bare {
        log("systemd-run not found: launching detached");
    }
    started.map_err(|e| {
        // Any other failure wrapping in a scope: systemd-run itself is the
        // program that failed to run, not the app it was asked to start.
        failure(if ctx.spawner == Spawner::SystemdScope && !bare { "systemd-run" } else { &program }, e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::exec::fake::FakeExecutor;
    use alpheus_common::temp_path::TempPath;
    use std::os::unix::fs::PermissionsExt;

    const BARE: &str = "example-app --flag";
    const SCOPED: &str = "systemd-run --user --scope --quiet --collect -- example-app --flag";

    /// A `$PATH` directory holding the one executable `example-app`.
    fn path_with_app(tag: &str) -> TempPath {
        let dir = TempPath::dir(tag);
        let app = dir.join("example-app");
        std::fs::write(&app, "").unwrap();
        std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    fn start(f: &FakeExecutor, spawner: Spawner, path: &TempPath) -> Result<(), String> {
        let path_dirs = [path.to_path_buf()];
        let ctx = RunContext { exec: f, spawner, path_dirs: &path_dirs };
        launch(&ctx, vec!["example-app".into(), "--flag".into()])
    }

    #[test]
    fn a_program_on_the_path_is_started_and_a_missing_one_is_said() {
        let f = FakeExecutor::new();
        f.ok(SCOPED, "");
        let empty = TempPath::dir("launch-missing");
        assert_eq!(start(&f, Spawner::SystemdScope, &empty), Err("example-app: program not found".into()));
        assert!(f.calls().is_empty(), "a missing program is never spawned");
        assert_eq!(start(&f, Spawner::SystemdScope, &path_with_app("launch-ok")), Ok(()));
        assert_eq!(f.calls(), [SCOPED]);
    }

    #[test]
    fn a_scope_that_fails_to_run_names_systemd_run() {
        let f = FakeExecutor::new();
        f.respond(SCOPED, Err(ExecError::Timeout));
        assert_eq!(start(&f, Spawner::SystemdScope, &path_with_app("launch-scope")), Err("systemd-run: timed out".into()));
    }

    #[test]
    fn a_bare_start_that_fails_names_the_program() {
        let path = path_with_app("launch-bare");
        let f = FakeExecutor::new();
        f.respond(BARE, Err(ExecError::Timeout));
        assert_eq!(start(&f, Spawner::Detached, &path), Err("example-app: timed out".into()));
        // The same when systemd-run is missing and the program is started without it.
        assert_eq!(start(&f, Spawner::SystemdScope, &path), Err("example-app: timed out".into()));
        assert_eq!(f.calls(), [BARE, SCOPED, BARE]);
    }
}
