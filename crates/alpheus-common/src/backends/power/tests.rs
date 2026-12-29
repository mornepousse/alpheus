//! Tests of the session power: `[quick]` and `[power]` read as the daemon reads them, the commands started.

use crate::backends::error::BackendError;
use crate::backends::power::action::PowerAction;
use crate::backends::power::keep_awake::KeepAwake;
use crate::backends::power::perform::Power;
use crate::backends::power::session_commands::SessionCommands;
use crate::backends::power::*;
use crate::config::power_menu::PowerConfig;
use crate::exec::argv::Argv;
use crate::exec::fake::FakeExecutor;
use crate::exec::scope;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn labels() {
    let l: Vec<_> = PowerAction::ALL.iter().map(|a| a.label()).collect();
    assert_eq!(l, vec!["Lock", "Log out", "Reboot", "Power off"]);
}

#[test]
fn only_reboot_and_power_off_ask() {
    let c: Vec<_> = PowerAction::ALL.iter().filter(|a| a.needs_confirm()).copied().collect();
    assert_eq!(c, vec![PowerAction::Reboot, PowerAction::Poweroff]);
}

#[test]
fn questions_use_the_action_words() {
    assert_eq!(PowerAction::Reboot.question(), Some("Reboot?"));
    assert_eq!(PowerAction::Poweroff.question(), Some("Power off?"));
    assert_eq!(PowerAction::Logout.question(), None);
    assert_eq!(PowerAction::Lock.question(), None);
}

/// A $PATH directory holding an executable for every program `c` names (the program is looked up
/// before it starts); the guard removes it.
fn bin_for(c: &SessionCommands) -> crate::temp_path::TempPath {
    use std::os::unix::fs::PermissionsExt;
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let bin = crate::temp_path::TempPath::dir(&format!("power-bin-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let rows = c.power.entry.iter().map(|e| &e.run);
    for program in [&c.lock, &c.logout, &c.reboot, &c.poweroff].into_iter().flatten().chain(rows).map(Argv::program) {
        let file = bin.join(program.trim());
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn sp(f: &Arc<FakeExecutor>, c: SessionCommands) -> (SessionPower, crate::temp_path::TempPath) {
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
    f.respond("session-logout --now", Ok(crate::exec::output::Output::fail(1, "late")));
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
    let dir = crate::temp_path::TempPath::new("power-scope");
    std::fs::create_dir_all(dir.join("systemd")).unwrap();
    let scope = format!("{} ", scope::SYSTEMD_RUN.join(" "));
    let mut c = SessionCommands { lock: Some(argv(&["alpheus-lock"])), ..SessionCommands::default() };
    c.power.entry = vec![crate::config::power_menu::entry::PowerEntryConfig {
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
    let dir = crate::temp_path::TempPath::dir("power-missing");
    std::fs::create_dir_all(dir.join("systemd")).unwrap();
    std::fs::write(dir.join("systemd/private"), "").unwrap();
    let bin = crate::temp_path::TempPath::dir("power-missing-bin");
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
fn an_empty_or_blank_command_hides_its_action_and_runs_nothing() {
    let f = Arc::new(FakeExecutor::new());
    let c = SessionCommands { lock: None, logout: None, reboot: None, poweroff: None, ..SessionCommands::default() };
    let (p, _bin) = sp(&f, c);
    for a in [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
        assert!(!p.commands.shows(a), "{a:?}");
        assert!(p.perform(a).is_err(), "{a:?}");
    }
    assert!(f.calls().is_empty(), "{:?}", f.calls());
}

#[test]
fn bar_toml_quick_commands_are_read_and_the_rest_is_ignored() {
    let text = "modules = [\"clock\"]\n[quick]\nstep = 10\nlock = [\"screen-lock\"]\nlogout = [\"session-logout\", \"--now\"]\nreboot = []\n[quick.keep_awake]\ntoggle = [\"x\"]\n";
    let c = SessionCommands::from_text(text).unwrap();
    let d = SessionCommands::default();
    assert_eq!(c.lock, Some(argv(&["screen-lock"])));
    assert_eq!(c.logout, Some(argv(&["session-logout", "--now"])));
    assert!(c.reboot.is_none(), "given and empty: hidden");
    assert_eq!(c.poweroff, d.poweroff, "absent: the default");
    assert_eq!(SessionCommands::from_text("height = 22\n").unwrap(), d);
}

#[test]
fn keep_awake_is_read_from_quick() {
    let ka = |t: &str| SessionCommands::from_text(t).unwrap().keep_awake;
    let flag = "file:/run/user/1000/flag";
    assert_eq!(
        ka(&format!("[quick]\nkeep_awake = {{ toggle = [\"my-awake\"], state = \"{flag}\" }}\n")),
        Some(KeepAwake { toggle: argv(&["my-awake"]), state: flag.into() })
    );
    assert_eq!(
        ka("[quick.keep_awake]\ntoggle = [\"my-awake\", \"--now\"]\n"),
        Some(KeepAwake { toggle: argv(&["my-awake", "--now"]), state: String::new() }),
        "no state: unknown"
    );
    assert_eq!(ka("[quick]\nkeep_awake = { toggle = [] }\n"), None, "no toggle: hidden");
    assert_eq!(ka("[quick]\nstep = 5\n"), None, "absent");
}

#[test]
fn a_missing_or_bad_bar_toml_gives_the_defaults() {
    let d = SessionCommands::default();
    let dir = crate::temp_path::TempPath::dir("session-commands");
    assert_eq!(SessionCommands::load(&dir.to_path_buf().join("bar.toml")), (d.clone(), None));
    let bad = dir.to_path_buf().join("bad.toml");
    std::fs::write(&bad, "[quick\n").unwrap();
    let (c, w) = SessionCommands::load(&bad);
    assert_eq!(c, d);
    assert!(w.unwrap().starts_with("bar.toml invalid"));
    let wrong = dir.to_path_buf().join("wrong.toml");
    std::fs::write(&wrong, "[quick]\nlock = \"screen-lock\"\n").unwrap();
    assert_eq!(SessionCommands::load(&wrong).0, d, "a key of the wrong type: the bar refuses the file too");
    std::fs::write(&wrong, "[quick]\nlock = [\"screen-lock\"]\n").unwrap();
    assert_eq!(SessionCommands::load(&wrong).0.lock, Some(argv(&["screen-lock"])));
}

#[test]
fn an_invalid_keep_awake_is_refused_like_the_daemon_refuses_it() {
    for (text, want) in [
        ("[quick]\nkeep_awake = { toggle = [\" \"] }", "a command's program is blank, line 2"),
        ("[quick]\nkeep_awake = { toggle = [\"a\", \"b\\u0000\"] }", "an argument of a command holds a NUL, line 2"),
        ("[quick]\nkeep_awake = { state = \"file:/x\" }", "quick.keep_awake.state without a toggle"),
        ("[quick]\nkeep_awake = { toggle = [], state = \"process:x\" }", "quick.keep_awake.state without a toggle"),
        ("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"proc:x\" }", "quick.keep_awake.state: "),
        ("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"file:\" }", "quick.keep_awake.state: "),
    ] {
        let err = SessionCommands::from_text(text).unwrap_err();
        assert!(err.starts_with(want), "{text}: {err}");
    }
}

#[test]
fn an_invalid_keep_awake_falls_back_with_the_invalid_message() {
    let dir = crate::temp_path::TempPath::dir("session-commands-ka");
    let f = dir.to_path_buf().join("bar.toml");
    std::fs::write(&f, "[quick]\nlock = [\"screen-lock\"]\nkeep_awake = { toggle = [\"a\"], state = \"proc:x\" }\n").unwrap();
    let (c, w) = SessionCommands::load(&f);
    assert_eq!(c, SessionCommands::default(), "the bar falls back on its defaults, so does the control center");
    assert!(w.unwrap().starts_with("bar.toml invalid: quick.keep_awake.state: "));
}

#[test]
fn a_valid_keep_awake_is_kept() {
    let c = SessionCommands::from_text("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"process:x\" }").unwrap();
    assert_eq!(c.keep_awake, Some(KeepAwake { toggle: argv(&["a"]), state: "process:x".into() }));
}

#[test]
fn quick_reads_follow_the_daemon() {
    let read = |t: &str| SessionCommands::from_text(t).unwrap();
    let d = SessionCommands::default();
    assert_eq!(d.night_light, None);
    assert!(d.kbd_backlight && d.airplane);
    assert_eq!(d.kbd_backlight_dir, Path::new("/sys/class/leds"));
    assert_eq!(d.rfkill_dir, Path::new("/sys/class/rfkill"));
    assert_eq!(d.dnd_until, (8, 0));
    assert_eq!(read("height = 22\n"), d, "absent keys keep their defaults");
    let nl = read("[quick]\nnight_light = { toggle = [\"my-night\"], state = \"process:gammastep\" }\n").night_light;
    assert_eq!(nl, Some(KeepAwake { toggle: argv(&["my-night"]), state: "process:gammastep".into() }));
    assert_eq!(read("[quick]\nnight_light = { toggle = [] }\n").night_light, None, "no toggle: hidden, as keep_awake");
    assert!(!read("[quick]\nkbd_backlight = false\n").kbd_backlight);
    assert!(!read("[quick]\nairplane = false\n").airplane);
    assert_eq!(read("[quick]\nrfkill_dir = \"/x\"\n").rfkill_dir, Path::new("/x"));
    assert_eq!(read("[quick]\nkbd_backlight_dir = \"/y\"\n").kbd_backlight_dir, Path::new("/y"));
    assert_eq!(read("[quick]\ndnd_until = \"7:30\"\n").dnd_until, (7, 30));
    for (text, key) in [
        ("[quick]\nrfkill_dir = \"rel\"\n", "quick.rfkill_dir"),
        ("[quick]\nkbd_backlight_dir = \"rel\"\n", "quick.kbd_backlight_dir"),
        ("[quick]\ndnd_until = \"24:00\"\n", "quick.dnd_until"),
        ("[quick]\nnight_light = { toggle = [\" \"] }\n", "a command's program is blank, line 2"),
        ("[quick]\nnight_light = { state = \"file:/x\" }\n", "quick.night_light.state without a toggle"),
    ] {
        let err = SessionCommands::from_text(text).unwrap_err();
        assert!(err.starts_with(key), "{text:?}: {err}");
    }
}

#[test]
fn power_entries_are_read_in_file_order() {
    let text = "[power]\nbuiltins = false\ncountdown = 5\n[[power.entry]]\nname = \"first\"\nrun = [\"a\"]\n[[power.entry]]\nname = \"second\"\nrun = [\"b\", \"c\"]\nconfirm = true\n";
    let p = SessionCommands::from_text(text).unwrap().power;
    assert!(!p.builtins);
    assert_eq!(p.countdown, 5);
    assert_eq!(p.entry[0].name, "first");
    assert_eq!(p.entry[1].name, "second");
    assert!(p.entry[1].confirm && !p.entry[0].confirm);
    assert_eq!(SessionCommands::default().power, PowerConfig::default());
    let err = SessionCommands::from_text("[[power.entry]]\nname = \"x\"\nrun = []\n").unwrap_err();
    assert_eq!(err, "a command is empty (expected: a list such as [program, argument]), line 3");
}
