//! Tests of the system set: each domain wired to its tool.

use crate::backends::env::Env;
use crate::backends::set::Backends;
use alpheus_common::backends::daemon;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::exec::fake::FakeExecutor;
use std::sync::Arc;

#[test]
fn system_wires_each_domain_to_its_tool() {
    let f = Arc::new(FakeExecutor::new());
    let dir = alpheus_common::temp_path::TempPath::new("backends-system");
    // The session command's program is looked up on $PATH before it starts.
    let bin = alpheus_common::temp_path::TempPath::dir("backends-system-bin");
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
    assert_eq!(b.displays.snapshot(), Err(daemon::NOT_RUNNING.to_string()));
    let progs: Vec<String> = f.calls().iter().map(|c| c.split(' ').next().unwrap().to_string()).collect();
    assert_eq!(progs, vec!["wpctl", "brightnessctl", "nmcli", "bluetoothctl", "powerprofilesctl", "systemctl"]);
}
