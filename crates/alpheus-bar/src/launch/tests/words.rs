//! Tests of `launch_words`: what is no command starts nothing and fails as a launch does.

use crate::launch::run::*;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;

#[test]
fn what_is_no_command_is_never_started() {
    let f = FakeExecutor::new();
    let ctx = RunContext { exec: &f, spawner: Spawner::Detached, path_dirs: &[] };
    assert_eq!(launch_words(&ctx, Vec::new()), Err(": program not found".into()));
    assert_eq!(launch_words(&ctx, vec!["  ".into()]), Err("  : program not found".into()));
    let nul = vec!["example-app".into(), "a\0b".into()];
    assert_eq!(launch_words(&ctx, nul), Err("example-app: an argument of a command holds a NUL".into()));
    assert!(f.calls().is_empty(), "{:?}", f.calls());
}
