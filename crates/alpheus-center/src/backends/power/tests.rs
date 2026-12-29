//! Tests of the session power: the session commands started.

use crate::backends::power::perform::Power;
use crate::backends::power::*;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope;
use std::path::PathBuf;
use std::sync::Arc;

/// A $PATH directory holding an executable for every program `c` names (the program is looked up
/// before it starts); the guard removes it.
fn bin_for(c: &SessionCommands) -> alpheus_common::temp_path::TempPath {
    use std::os::unix::fs::PermissionsExt;
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let bin = alpheus_common::temp_path::TempPath::dir(&format!("power-bin-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let rows = c.power.entry.iter().map(|e| &e.run);
    for program in [&c.lock, &c.logout, &c.reboot, &c.poweroff].into_iter().flatten().chain(rows).map(Argv::program) {
        let file = bin.join(program.trim());
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn sp(f: &Arc<FakeExecutor>, c: SessionCommands) -> (SessionPower, alpheus_common::temp_path::TempPath) {
    let bin = bin_for(&c);
    (SessionPower::new(f.clone(), c, PathBuf::from("/nonexistent"), vec![bin.to_path_buf()]), bin)
}

fn argv(v: &[&str]) -> Argv {
    Argv::new(v.iter().map(|s| s.to_string()).collect()).unwrap()
}

#[test]
fn the_defaults_are_neutral_and_log_out_is_absent() {
    let f = Arc::new(FakeExecutor::new());
    for l in ["alpheus-lock", "systemctl reboot", "systemctl poweroff"] {
        f.ok(l, "");
    }
    let (p, _bin) = sp(&f, SessionCommands::default());
    let shown: Vec<_> = PowerAction::ALL.iter().filter(|a| p.commands.shows(**a)).copied().collect();
    assert_eq!(shown, vec![PowerAction::Lock, PowerAction::Reboot, PowerAction::Poweroff]);
    for a in shown {
        p.perform(a).unwrap();
    }
    assert_eq!(f.calls(), vec!["alpheus-lock", "systemctl reboot", "systemctl poweroff"]);
}

#[test]
fn configured_commands_run_as_given() {
    let f = Arc::new(FakeExecutor::new());
    for l in ["screen-lock -f", "session-logout --now", "my-reboot --now", "my-off"] {
        f.ok(l, "");
    }
    let c = SessionCommands {
        lock: Some(argv(&["screen-lock", "-f"])),
        logout: Some(argv(&["session-logout", "--now"])),
        reboot: Some(argv(&["my-reboot", "--now"])),
        poweroff: Some(argv(&["my-off"])),
        ..SessionCommands::default()
    };
    let (p, _bin) = sp(&f, c);
    for a in [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
        p.perform(a).unwrap();
    }
    assert_eq!(f.calls(), vec!["screen-lock -f", "session-logout --now", "my-reboot --now", "my-off"]);
}

/// A user's session command starts like the bar starts it, detached: a log out that outlives
/// the TUI's 2 s limit must not be killed, and what it exits with is not waited for.
#[test]
fn configured_session_commands_are_started_detached_not_run_with_a_limit() {
    let f = Arc::new(FakeExecutor::new());
    // `run` would turn this exit status into a failure; a detached start never sees it.
    f.respond("session-logout --now", Ok(alpheus_common::exec::output::Output::fail(1, "late")));
    f.ok("my-reboot", "");
    f.ok("my-off", "");
    let c = SessionCommands {
        logout: Some(argv(&["session-logout", "--now"])),
        reboot: Some(argv(&["my-reboot"])),
        poweroff: Some(argv(&["my-off"])),
        ..SessionCommands::default()
    };
    let (p, _bin) = sp(&f, c);
    for a in [PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
        assert_eq!(p.perform(a), Ok(()), "{a:?}");
    }
}

/// Under systemd's user manager the locker runs in its own scope (it outlives the daemon's
/// control group); without it, bare. The control center's Lock and a user row both.
#[test]
fn a_session_command_runs_in_its_own_scope_under_systemd() {
    let dir = alpheus_common::temp_path::TempPath::new("power-scope");
    std::fs::create_dir_all(dir.join("systemd")).unwrap();
    let scope = format!("{} ", scope::SYSTEMD_RUN.join(" "));
    let mut c = SessionCommands { lock: Some(argv(&["alpheus-lock"])), ..SessionCommands::default() };
    c.power.entry = vec![alpheus_common::config::power_menu::entry::PowerEntryConfig {
        name: "Wipe".into(),
        icon: None,
        run: argv(&["my-wipe", "--now"]),
        confirm: false,
        countdown: None,
    }];
    let bare = Arc::new(FakeExecutor::new());
    bare.ok("alpheus-lock", "");
    bare.ok("my-wipe --now", "");
    let bin = bin_for(&c);
    let p = SessionPower::new(bare.clone(), c.clone(), dir.join("none"), vec![bin.to_path_buf()]);
    p.perform(PowerAction::Lock).unwrap();
    p.entry(0).unwrap();
    assert_eq!(bare.calls(), ["alpheus-lock", "my-wipe --now"]);
    std::fs::write(dir.join("systemd/private"), "").unwrap();
    let scoped = Arc::new(FakeExecutor::new());
    scoped.ok(&format!("{scope}alpheus-lock"), "");
    scoped.ok(&format!("{scope}my-wipe --now"), "");
    let p = SessionPower::new(scoped.clone(), c, dir.to_path_buf(), vec![bin.to_path_buf()]);
    p.perform(PowerAction::Lock).unwrap();
    p.entry(0).unwrap();
    assert_eq!(scoped.calls(), [format!("{scope}alpheus-lock"), format!("{scope}my-wipe --now")]);
}

/// `systemd-run` starts the program detached, so a locker that is not installed (a package of its
/// own) would "succeed" and nothing would lock: it is looked up first and reported, in a scope or not.
#[test]
fn a_program_that_is_not_installed_is_reported_and_nothing_is_started() {
    let dir = alpheus_common::temp_path::TempPath::dir("power-missing");
    std::fs::create_dir_all(dir.join("systemd")).unwrap();
    std::fs::write(dir.join("systemd/private"), "").unwrap();
    let bin = alpheus_common::temp_path::TempPath::dir("power-missing-bin");
    let f = Arc::new(FakeExecutor::new());
    let c = SessionCommands { lock: Some(argv(&["alpheus-lock"])), ..SessionCommands::default() };
    for runtime in [dir.to_path_buf(), dir.join("none")] {
        let p = SessionPower::new(f.clone(), c.clone(), runtime, vec![bin.to_path_buf()]);
        assert_eq!(p.perform(PowerAction::Lock), Err(BackendError::Missing { tool: "alpheus-lock".into() }));
    }
    assert!(f.calls().is_empty(), "{:?}", f.calls());
}

#[test]
fn an_action_that_is_not_configured_says_so() {
    let f = Arc::new(FakeExecutor::new());
    let (p, _bin) = sp(&f, SessionCommands::default());
    assert_eq!(p.perform(PowerAction::Logout), Err(BackendError::NotConfigured("Log out is not configured in bar.toml's [quick]".into())));
}

#[test]
fn a_command_turned_off_hides_its_action_and_runs_nothing() {
    let f = Arc::new(FakeExecutor::new());
    let c = SessionCommands { lock: None, logout: None, reboot: None, poweroff: None, ..SessionCommands::default() };
    let (p, _bin) = sp(&f, c);
    for a in [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
        assert!(!p.commands.shows(a), "{a:?}");
        assert!(p.perform(a).is_err(), "{a:?}");
    }
    assert!(f.calls().is_empty(), "{:?}", f.calls());
}
