//! Tests of `focus_window`: the template is run with the window in it.

use crate::launch::run::focus_window;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;

#[test]
fn the_window_is_focused_and_a_start_that_fails_is_said() {
    let template = Argv::fixed(&["example-wm", "focus", "{window}"]);
    let f = FakeExecutor::new();
    f.ok("example-wm focus 7", "");
    assert_eq!(focus_window(&f, &template, "7"), Ok(()));
    assert_eq!(f.calls(), ["example-wm focus 7"]);

    assert_eq!(focus_window(&FakeExecutor::new(), &template, "7"), Err(ExecError::NotFound));
}
