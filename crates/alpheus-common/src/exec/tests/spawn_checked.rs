//! Tests of `spawn_checked`: a command built at run time is started, or its refusal is the failure.

use crate::exec::argv::Argv;
use crate::exec::executor::spawn_checked;
use crate::exec::fake::FakeExecutor;

#[test]
fn a_built_command_is_started_and_a_refused_one_is_a_failed_start() {
    let f = FakeExecutor::new();
    f.ok("example-app", "");
    assert_eq!(spawn_checked(&f, Argv::new(vec!["example-app".into()])), Ok(()));
    assert_eq!(f.calls(), ["example-app"]);

    assert!(spawn_checked(&f, Argv::new(Vec::new())).is_err());
    assert_eq!(f.calls(), ["example-app"], "a refused command starts nothing");
}
