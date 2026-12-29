//! Tests of the executor that refuses the blocking call.

use crate::sys::nonblocking::*;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::captured::limits::CaptureLimits;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::fake::FakeExecutor;
use std::time::Duration;

#[test]
fn run_is_refused_and_never_reaches_the_executor() {
    let fake = FakeExecutor::new();
    fake.ok("wpctl status", "ok");
    let e = NonBlocking(fake);
    assert_eq!(e.run("wpctl", &["status"]), Err(ExecError::Io(REFUSED.into())));
    assert!(e.0.calls().is_empty(), "run must not even be attempted: {:?}", e.0.calls());
}

#[test]
fn spawn_and_stream_are_delegated() {
    let fake = FakeExecutor::new();
    fake.ok("alpheus-toggle sound", "");
    fake.stream_ok("pw-dump -m -N -R", b"[]");
    let e = NonBlocking(fake);
    assert_eq!(e.spawn("alpheus-toggle", &["sound"]), Ok(()));
    assert!(e.stream("pw-dump", &["-m", "-N", "-R"]).is_ok());
    assert_eq!(e.0.calls(), ["alpheus-toggle sound", "pw-dump -m -N -R"]);
}

#[test]
fn capture_is_delegated_to_the_executor() {
    let fake = FakeExecutor::new();
    let c = Captured { stdout: b"a\n".to_vec(), end: CaptureEnd::Exited(Some(0)) };
    fake.capture_ok("fake-list", c.clone());
    let e = NonBlocking(fake);
    let l = CaptureLimits { deadline: Duration::from_secs(1), max_bytes: 10, max_lines: 10 };
    assert_eq!(e.capture("fake-list", &[], l), Ok(c));
}

#[test]
fn run_with_stdin_file_is_delegated() {
    let fake = FakeExecutor::new();
    fake.ok("wl-copy --type image/png", "");
    let path = std::env::temp_dir().join(format!("alpheus-nonblocking-{}", std::process::id()));
    std::fs::write(&path, b"png").unwrap();
    let e = NonBlocking(fake);
    assert_eq!(e.run_with_stdin_file("wl-copy", &["--type", "image/png"], &path, Duration::from_secs(1)), Ok(Some(0)));
    assert_eq!(e.0.inputs(), [("wl-copy --type image/png".to_string(), b"png".to_vec())]);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn spawn_with_input_is_delegated() {
    let fake = FakeExecutor::new();
    fake.ok("nmcli --ask device wifi connect X", "");
    let e = NonBlocking(fake);
    assert_eq!(e.spawn_with_input("nmcli", &["--ask", "device", "wifi", "connect", "X"], &[b"fake-pass", b"\n"]), Ok(()));
    assert_eq!(e.0.inputs(), [("nmcli --ask device wifi connect X".to_string(), b"fake-pass\n".to_vec())]);
}

#[test]
fn spawn_with_env_is_delegated() {
    let fake = FakeExecutor::new();
    fake.ok("hook-x a", "");
    let e = NonBlocking(fake);
    assert_eq!(e.spawn_with_env("hook-x", &["a"], &[("ALPHEUS_EVENT", "dnd")], &["ALPHEUS_DND"]), Ok(()));
    assert_eq!(e.0.unsets(), [vec!["ALPHEUS_DND".to_string()]]);
    assert_eq!(e.0.envs(), [("hook-x a".to_string(), vec![("ALPHEUS_EVENT".to_string(), "dnd".to_string())])]);
}
