//! Tests of what `backends/mod.rs` holds: the error's sentences, `run_ok`, the system set wired to its tools.

use crate::backends::*;
use crate::backends::{run_ok, spawn_ok, unparsable};
use crate::exec::ExecError;
use crate::exec::Output;
use crate::exec::fake::FakeExecutor;
use std::sync::Arc;

#[test]
fn messages_in_english() {
    let m = |e: BackendError| e.to_string();
    assert_eq!(m(BackendError::Missing { tool: "wpctl".into() }), "wpctl not found");
    assert_eq!(m(BackendError::Timeout { tool: "bluetoothctl".into() }), "bluetoothctl is not responding");
    assert_eq!(
        m(BackendError::Failed { tool: "nmcli".into(), code: Some(8), stderr: "Error: boom\nmore".into() }),
        "nmcli failed (code 8): Error: boom"
    );
    assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: Some(1), stderr: "".into() }), "nmcli failed (code 1)");
    assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: None, stderr: "".into() }), "nmcli failed");
    assert_eq!(m(unparsable("wpctl", "missing section")), "unreadable output from wpctl: missing section");
    assert_eq!(m(BackendError::Daemon("the alpheus daemon is not running".into())), "the alpheus daemon is not running");
    assert_eq!(m(BackendError::NotConfigured("Log out is not configured".into())), "Log out is not configured");
}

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

#[test]
fn system_wires_each_domain_to_its_tool() {
    let f = Arc::new(FakeExecutor::new());
    let dir = crate::temp_path::TempPath::new("backends-system");
    // The session command's program is looked up on $PATH before it starts.
    let bin = crate::temp_path::TempPath::dir("backends-system-bin");
    std::fs::write(bin.join("systemctl"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin.join("systemctl"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path = bin.as_os_str().to_owned();
    let env: Env = Arc::new(move |k| (k == "PATH").then(|| path.clone()));
    let b = Backends::system(f.clone(), dir.to_path_buf(), SessionCommands::default(), env);
    let _ = b.sound.volume();
    let _ = b.brightness.get();
    let _ = b.network.status();
    let _ = b.bluetooth.status();
    let _ = b.energy.profiles();
    let _ = b.power.perform(PowerAction::Poweroff);
    // The displays ask the daemon's socket in the runtime directory, never a command.
    assert_eq!(b.displays.snapshot(), Err(displays::NOT_RUNNING.to_string()));
    let progs: Vec<String> = f.calls().iter().map(|c| c.split(' ').next().unwrap().to_string()).collect();
    assert_eq!(progs, vec!["wpctl", "brightnessctl", "nmcli", "bluetoothctl", "powerprofilesctl", "systemctl"]);
}
