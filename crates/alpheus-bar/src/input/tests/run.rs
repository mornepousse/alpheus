use super::super::actions::run::*;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;

#[test]
fn run_through_the_injected_executor() {
    let fake = FakeExecutor::new();
    let _ = run(&fake, &["alpheus-wm".into(), "workspace".into(), "4".into(), "HDMI-A-1".into()]);
    assert_eq!(run(&fake, &[]), Ok(()));
    assert_eq!(fake.calls(), ["alpheus-wm workspace 4 HDMI-A-1"]);
}

/// A failed start logs a fixed line: never the command, whose program or arguments may name the
/// user, nor the error's own text.
#[test]
fn a_failed_start_logs_a_kind_word_and_no_command() {
    let argv = vec!["/home/someone/bin/open".to_string(), "--file".into(), "/home/someone/notes".into()];
    let fake = FakeExecutor::new();
    let mut lines = Vec::new();
    assert_eq!(run_logged(&fake, &argv, &mut |l| lines.push(l.to_string())), Err("not found"), "the kind, for the bubble");
    assert_eq!(lines, ["action: could not start (not found)"]);
    let fake = FakeExecutor::new();
    fake.respond("/home/someone/bin/open --file /home/someone/notes", Err(ExecError::Io("/home/someone/notes: busy".into())));
    let mut lines = Vec::new();
    let _ = run_logged(&fake, &argv, &mut |l| lines.push(l.to_string()));
    assert_eq!(lines, ["action: could not start (io)"]);
    let ok = FakeExecutor::new();
    ok.ok("/home/someone/bin/open --file /home/someone/notes", "");
    let mut lines = Vec::new();
    assert_eq!(run_logged(&ok, &argv, &mut |l| lines.push(l.to_string())), Ok(()));
    assert!(lines.is_empty(), "a start that works logs nothing: {lines:?}");
    assert_eq!(run_logged(&fake, &[], &mut |l| lines.push(l.to_string())), Ok(()));
    assert!(lines.is_empty(), "an empty command is nothing to run");
}
