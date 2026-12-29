//! Tests of the commands run for a backend: every failure of the executor becomes the backend's error.

use crate::backends::error::BackendError;
use crate::backends::result::{run_ok, spawn_ok};
use crate::exec::error::ExecError;
use crate::exec::fake::FakeExecutor;
use crate::exec::output::Output;

#[test]
fn run_ok_converts_failures() {
    let f = FakeExecutor::new();
    f.ok("a ok", "output");
    f.respond("a ko", Ok(Output::fail(2, "bad")));
    f.respond("a slow", Err(ExecError::Timeout));
    f.respond("a io", Err(ExecError::Io("broken pipe".into())));
    assert_eq!(run_ok(&f, "a", &["ok"]), Ok("output".into()));
    assert_eq!(run_ok(&f, "a", &["ko"]), Err(BackendError::Failed { tool: "a".into(), code: Some(2), stderr: "bad".into() }));
    assert_eq!(run_ok(&f, "a", &["slow"]), Err(BackendError::Timeout { tool: "a".into() }));
    assert_eq!(run_ok(&f, "a", &["io"]), Err(BackendError::Failed { tool: "a".into(), code: None, stderr: "broken pipe".into() }));
    assert_eq!(run_ok(&f, "missing", &[]), Err(BackendError::Missing { tool: "missing".into() }));
    assert_eq!(spawn_ok(&f, "missing", &[]), Err(BackendError::Missing { tool: "missing".into() }));
}
