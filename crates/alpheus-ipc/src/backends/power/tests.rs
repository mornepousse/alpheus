//! Tests of `PowerAction` and of `SessionCommands`: `[quick]` and `[power]` read as the daemon reads them.

use crate::backends::power::action::PowerAction;
use crate::backends::power::keep_awake::KeepAwake;
use crate::backends::power::session_commands::SessionCommands;
use alpheus_common::config::power_menu::PowerConfig;
use alpheus_common::exec::argv::Argv;
use std::path::Path;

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

fn argv(v: &[&str]) -> Argv {
    Argv::new(v.iter().map(|s| s.to_string()).collect()).unwrap()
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
    let dir = alpheus_common::temp_path::TempPath::dir("session-commands");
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
fn the_center_s_read_of_bar_toml_does_not_block_on_a_fifo() {
    let dir = alpheus_common::temp_path::TempPath::dir("session-commands-fifo");
    let path = dir.join("bar.toml");
    alpheus_common::temp_path::mkfifo(&path);
    let message = alpheus_common::temp_path::promptly(move || SessionCommands::load(&path).1).unwrap();
    assert!(message.starts_with("bar.toml unreadable:"), "{message}");
}

#[test]
fn an_invalid_keep_awake_falls_back_with_the_invalid_message() {
    let dir = alpheus_common::temp_path::TempPath::dir("session-commands-ka");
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
