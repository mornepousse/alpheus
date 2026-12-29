//! Tests of `launch`: the bare start, the scope and the names an error gives.

use crate::launch::run::*;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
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
    launch(&ctx, &Argv::fixed(&["example-app", "--flag"]))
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
