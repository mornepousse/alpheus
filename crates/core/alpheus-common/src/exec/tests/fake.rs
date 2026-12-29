//! The fake executor: programmed answers, logged calls, fake watched children.

use crate::exec::captured::Captured;
use crate::exec::captured::end::CaptureEnd;
use crate::exec::captured::limits::CaptureLimits;
use crate::exec::error::ExecError;
use crate::exec::executor::Executor;
use crate::exec::fake::FakeExecutor;
use crate::exec::output::Output;
use std::path::Path;
use std::time::{Duration, Instant};

#[test]
fn unprogrammed_command_not_found_and_logged() {
    let f = FakeExecutor::new();
    assert_eq!(f.run("wpctl", &["status"]), Err(ExecError::NotFound));
    assert_eq!(f.calls(), vec!["wpctl status".to_string()]);
}

#[test]
fn programmed_response() {
    let f = FakeExecutor::new();
    f.ok("nmcli -t radio wifi", "enabled\n");
    f.respond("bluetoothctl show", Err(ExecError::Timeout));
    assert_eq!(f.run("nmcli", &["-t", "radio", "wifi"]).unwrap().stdout, "enabled\n");
    assert_eq!(f.run("bluetoothctl", &["show"]), Err(ExecError::Timeout));
}

#[test]
fn spawn_logged() {
    let f = FakeExecutor::new();
    f.ok("screen-lock", "");
    assert_eq!(f.spawn("screen-lock", &[]), Ok(()));
    assert_eq!(f.spawn("unknown", &[]), Err(ExecError::NotFound));
    assert_eq!(f.calls(), vec!["screen-lock".to_string(), "unknown".to_string()]);
}

#[test]
fn simulated_delay() {
    let f = FakeExecutor::with_delay(Duration::from_millis(50));
    let t = Instant::now();
    let _ = f.run("wpctl", &["status"]);
    assert!(t.elapsed() >= Duration::from_millis(50));
}

#[test]
fn fake_capture_honours_the_delay() {
    let f = FakeExecutor::with_delay(Duration::from_millis(200));
    let l = CaptureLimits { deadline: Duration::from_secs(1), max_bytes: 10, max_lines: 10 };
    let t = Instant::now();
    let _ = f.capture("journalctl", &[], l);
    assert!(t.elapsed() >= Duration::from_millis(200));
}

#[test]
fn fake_records_capture_limits() {
    let f = FakeExecutor::new();
    let a = CaptureLimits { deadline: Duration::from_secs(2), max_bytes: 1 << 20, max_lines: 1001 };
    let b = CaptureLimits { deadline: Duration::from_secs(5), max_bytes: 4 << 20, max_lines: 501 };
    let _ = f.capture("journalctl", &["-n", "1"], a);
    let _ = f.capture("coredumpctl", &[], b);
    assert_eq!(f.limits(), [("journalctl -n 1".to_string(), a), ("coredumpctl".to_string(), b)]);
}

#[test]
fn programmed_stream() {
    use std::io::Read;
    let f = FakeExecutor::new();
    f.stream_ok("pw-dump -m -N -R", b"[]\n");
    f.stream_err("broken", ExecError::Timeout);
    let mut text = String::new();
    f.stream("pw-dump", &["-m", "-N", "-R"]).unwrap().read_to_string(&mut text).unwrap();
    assert_eq!(text, "[]\n");
    assert_eq!(f.stream("broken", &[]).err(), Some(ExecError::Timeout));
    assert_eq!(f.stream("unknown", &[]).err(), Some(ExecError::NotFound), "never a real tool");
    assert_eq!(f.calls(), ["pw-dump -m -N -R", "broken", "unknown"]);
}

#[test]
fn capture_programmed_and_logged() {
    let f = FakeExecutor::new();
    let c = Captured { stdout: b"x\n".to_vec(), end: CaptureEnd::Exited(Some(0)) };
    f.capture_ok("my-menu --list", c.clone());
    f.capture_err("slow-menu", ExecError::Io("boom".into()));
    let l = CaptureLimits { deadline: Duration::from_secs(1), max_bytes: 10, max_lines: 10 };
    assert_eq!(f.capture("my-menu", &["--list"], l), Ok(c));
    assert_eq!(f.capture("slow-menu", &[], l), Err(ExecError::Io("boom".into())));
    assert_eq!(f.capture("other", &[], l), Err(ExecError::NotFound));
    assert_eq!(f.calls(), ["my-menu --list", "slow-menu", "other"]);
}

#[test]
fn spawn_with_env_records_the_line_and_the_variables() {
    let f = FakeExecutor::new();
    f.ok("hook-x a", "");
    assert_eq!(f.spawn_with_env("hook-x", &["a"], &[("ALPHEUS_EVENT", "dnd")], &["ALPHEUS_X"]), Ok(()));
    assert_eq!(f.spawn_with_env("hook-y", &[], &[("A", "1")], &[]), Err(ExecError::NotFound), "never a real tool");
    assert!(matches!(f.spawn_with_env("hook-x", &["a"], &[("A=B", "x")], &[]), Err(ExecError::Io(_))));
    assert_eq!(f.calls(), ["hook-x a", "hook-y"]);
    assert_eq!(f.unsets(), [vec!["ALPHEUS_X".to_string()], Vec::<String>::new()]);
    assert_eq!(
        f.envs(),
        [
            ("hook-x a".to_string(), vec![("ALPHEUS_EVENT".to_string(), "dnd".to_string())]),
            ("hook-y".to_string(), vec![("A".to_string(), "1".to_string())])
        ]
    );
}

#[test]
fn spawn_with_input_records_the_line_and_the_input() {
    let f = FakeExecutor::new();
    f.ok("nmcli --ask device wifi connect Bureau-Test", "");
    let args = ["--ask", "device", "wifi", "connect", "Bureau-Test"];
    assert_eq!(f.spawn_with_input("nmcli", &args, &[b"fake-pass", b"\n"]), Ok(()));
    assert_eq!(f.spawn_with_input("nmcli", &["x"], &[b"y"]), Err(ExecError::NotFound), "never a real tool");
    assert_eq!(f.calls(), ["nmcli --ask device wifi connect Bureau-Test", "nmcli x"]);
    assert_eq!(
        f.inputs(),
        [("nmcli --ask device wifi connect Bureau-Test".to_string(), b"fake-pass\n".to_vec()), ("nmcli x".to_string(), b"y".to_vec())]
    );
    assert!(f.calls().iter().all(|c| !c.contains("fake-pass")), "the input is not on the line");
}

#[test]
fn pauses_and_resumes_are_counted_while_running() {
    let f = FakeExecutor::new();
    f.watch_ok("player", None);
    let mut p = f.spawn_watched("player", &[], None).unwrap();
    assert!(p.pause() && p.pause() && p.resume());
    let child = &f.children()[0];
    assert_eq!((child.pauses(), child.resumes()), (2, 1));
    child.end(Some(0));
    assert!(!p.pause() && !p.resume(), "ended: nothing sent");
    assert_eq!((child.pauses(), child.resumes()), (2, 1));
}

#[test]
fn a_fake_child_reports_the_pid_the_test_gives() {
    let f = FakeExecutor::new();
    f.watch_ok("term", None);
    let child = f.spawn_watched("term", &[], None).unwrap();
    assert_eq!(child.pid(), None);
    f.children()[0].set_pid(4242);
    assert_eq!(child.pid(), Some(4242));
}

#[test]
fn spawn_watched_records_the_line_and_the_test_ends_the_child() {
    let f = FakeExecutor::new();
    f.watch_ok("recorder", Some(Some(0)));
    f.watch_ok("editor", None);
    f.watch_err("broken", ExecError::Io("boom".into()));
    let out = Path::new("/tmp/x.txt");
    let mut rec = f.spawn_watched("recorder", &["-f", "a.mp4"], Some(out)).unwrap();
    let mut ed = f.spawn_watched("editor", &["b.png"], None).unwrap();
    assert!(f.spawn_watched("broken", &[], None).is_err());
    assert_eq!(f.spawn_watched("other", &[], None).err(), Some(ExecError::NotFound), "never a real tool");
    assert_eq!(f.calls(), ["recorder -f a.mp4", "editor b.png", "broken", "other"]);
    let children = f.children();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].stdout().as_deref(), Some(out));
    assert!(rec.exit_fd().is_none());
    assert_eq!(rec.try_exit(), None);
    assert!(rec.interrupt(), "it ran");
    assert_eq!(rec.try_exit(), Some(Some(0)), "its programmed end on an interrupt");
    assert!(!rec.interrupt(), "ended: nothing sent");
    assert_eq!(children[0].interrupts(), 1);
    assert!(ed.interrupt());
    assert_eq!(ed.wait_exit(Duration::from_secs(2)), None, "an editor ends when the test says");
    children[1].end(Some(3));
    assert_eq!(ed.try_exit(), Some(Some(3)));
    assert_eq!(children[1].waits(), [Duration::from_secs(2)]);
    drop(rec);
    assert!(!children[0].killed(), "it had ended");
    let running = f.spawn_watched("editor", &[], None).unwrap();
    drop(running);
    assert!(f.children()[2].killed());
    let released = f.spawn_watched("editor", &[], None).unwrap();
    released.release();
    assert!(f.children()[3].released() && !f.children()[3].killed(), "let run on, never killed");
}

#[test]
fn run_with_stdin_file_records_the_line_and_the_file_content_and_answers_the_exit() {
    let f = FakeExecutor::new();
    let path = std::env::temp_dir().join(format!("alpheus-fake-stdin-{}", std::process::id()));
    std::fs::write(&path, b"\x89PNG fake").unwrap();
    let limit = Duration::from_secs(5);
    f.ok("wl-copy --type image/png", "");
    f.respond("wl-copy bad", Ok(Output { code: Some(1), stdout: String::new(), stderr: String::new() }));
    assert_eq!(f.run_with_stdin_file("wl-copy", &["--type", "image/png"], &path, limit), Ok(Some(0)));
    assert_eq!(f.run_with_stdin_file("wl-copy", &["bad"], &path, limit), Ok(Some(1)), "the programmed exit code");
    assert_eq!(f.run_with_stdin_file("wl-copy", &["x"], &path, limit), Err(ExecError::NotFound), "never a real tool");
    assert_eq!(f.inputs().len(), 3);
    assert_eq!(f.inputs()[0], ("wl-copy --type image/png".to_string(), b"\x89PNG fake".to_vec()));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(f.run_with_stdin_file("wl-copy", &[], &path, limit), Err(ExecError::Io(_))), "a missing file is an error");
}
