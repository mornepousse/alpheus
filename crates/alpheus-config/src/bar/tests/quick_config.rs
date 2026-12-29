//! What a whole `bar.toml` gives for `quick_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::panels::quick_config::QuickConfig;
use crate::panels::toggle_config::ToggleConfig;
use alpheus_common::exec::argv::{Argv, Override};
use std::path::PathBuf;

/// `wifi_more` as given; absent, left to the default (the managed window); an explicit empty list hides
/// `More…`.
#[test]
fn wifi_more_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().wifi_more, Override::Default, "absent: the managed window");
    let c = BarConfig::from_text("[quick]\nwifi_more = [\"foot\", \"-e\", \"nmtui\"]\n").unwrap();
    assert_eq!(c.quick.wifi_more, Override::Run(Argv::fixed(&["foot", "-e", "nmtui"])));
    let hidden = BarConfig::from_text("[quick]\nwifi_more = []\n").unwrap();
    assert_eq!(hidden.quick.wifi_more, Override::Off, "an explicit empty list");
    for (t, want) in [
        ("[quick]\nwifi_more = [\" \"]", "a command's program is blank, line 2"),
        ("[quick]\nwifi_more = [\"foot\", \"a\\u0000b\"]", "an argument of a command holds a NUL, line 2"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nwifi_mor = []").unwrap_err().contains("wifi_mor"), "unknown key refused");
}

/// `vpn_more` is read as `wifi_more` is.
#[test]
fn vpn_more_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().vpn_more, Override::Default, "absent: the managed window");
    let c = BarConfig::from_text("[quick]\nvpn_more = [\"foot\", \"-e\", \"nmtui-edit\"]\n").unwrap();
    assert_eq!(c.quick.vpn_more, Override::Run(Argv::fixed(&["foot", "-e", "nmtui-edit"])));
    let hidden = BarConfig::from_text("[quick]\nvpn_more = []\n").unwrap();
    assert_eq!(hidden.quick.vpn_more, Override::Off, "an explicit empty list");
    for (t, want) in [
        ("[quick]\nvpn_more = [\" \"]", "a command's program is blank, line 2"),
        ("[quick]\nvpn_more = [\"foot\", \"a\\u0000b\"]", "an argument of a command holds a NUL, line 2"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nvpn_mor = []").unwrap_err().contains("vpn_mor"), "unknown key refused");
}

/// `mixer` is read as `wifi_more` is: as given, absent left to the default, `[]` hides the row.
#[test]
fn mixer_is_read_checked_and_resolved() {
    assert_eq!(QuickConfig::default().mixer, Override::Default, "absent: the managed window");
    let c = BarConfig::from_text("[quick]\nmixer = [\"foot\", \"-e\", \"wiremix\"]\n").unwrap();
    assert_eq!(c.quick.mixer, Override::Run(Argv::fixed(&["foot", "-e", "wiremix"])));
    let hidden = BarConfig::from_text("[quick]\nmixer = []\n").unwrap();
    assert_eq!(hidden.quick.mixer, Override::Off);
    for (t, want) in [
        ("[quick]\nmixer = [\" \"]", "a command's program is blank, line 2"),
        ("[quick]\nmixer = [\"foot\", \"a\\u0000b\"]", "an argument of a command holds a NUL, line 2"),
    ] {
        let e = BarConfig::from_text(t).unwrap_err();
        assert!(e.contains(want), "{t}: {e}");
    }
}

#[test]
fn quick_defaults_and_settings() {
    let d = BarConfig::default();
    assert!(d.modules.contains(&ModuleId::Quick), "on by default");
    assert_eq!(d.modules[d.modules.len() - 2..], [ModuleId::Clock, ModuleId::Power], "the clock, then the power button, last");
    assert_eq!(ModuleId::Quick.name(), "quick");
    let q = &d.quick;
    assert_eq!(q.step, 5);
    assert_eq!((&q.keep_awake, &q.night_light), (&ToggleConfig::default(), &ToggleConfig::default()), "no toggle: rows hidden");
    assert_eq!(q.lock, cmd(&["alpheus-lock"]));
    assert!(q.logout.is_none(), "no neutral logout: the button is hidden");
    assert_eq!(q.reboot, cmd(&["systemctl", "reboot"]));
    assert_eq!(q.poweroff, cmd(&["systemctl", "poweroff"]));
    assert_eq!(BarConfig::from_text("height = 22").unwrap().quick, QuickConfig::default(), "absent: defaults");
    let c = BarConfig::from_text(
        "[quick]\nstep = 10\n\
             keep_awake = { toggle = [\"my-menu\", \"Système · Garder éveillé\"], state = \"file:$XDG_RUNTIME_DIR/garder-eveille\" }\n\
             night_light = { toggle = [\"fake-night\"], state = \"process:hyprsunset\" }\n\
             logout = [\"wm-set\", \"exit\"]\nlock = []\n",
    )
    .unwrap();
    assert_eq!(c.quick.step, 10);
    assert_eq!(c.quick.keep_awake.toggle, cmd(&["my-menu", "Système · Garder éveillé"]));
    assert_eq!(c.quick.keep_awake.state, "file:$XDG_RUNTIME_DIR/garder-eveille");
    assert_eq!((c.quick.night_light.toggle.clone(), c.quick.night_light.state.as_str()), (cmd(&["fake-night"]), "process:hyprsunset"));
    assert_eq!(c.quick.logout, cmd(&["wm-set", "exit"]));
    assert!(c.quick.lock.is_none(), "an empty command hides its button");
    assert_eq!(c.quick.reboot, cmd(&["systemctl", "reboot"]), "the others keep their defaults");
    for t in ["[quick]\nstep = 1", "[quick]\nstep = 25"] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn quick_glyph_defaults_to_tune() {
    assert_eq!(BarConfig::default().quick.glyph, "\u{F062E}");
    assert_eq!(BarConfig::from_text("[quick]\nglyph = \"\"").unwrap().quick.glyph, "", "empty: no cell");
}

#[test]
fn quick_glyph_refuses_a_control_character() {
    for text in ["[quick]\nglyph = \"\\t\"", "[quick]\nglyph = \"\\n\""] {
        let e = BarConfig::from_text(text).unwrap_err();
        assert!(e.contains("quick.glyph"), "{text}: {e}");
    }
}

#[test]
fn quick_glyph_of_two_characters_is_refused() {
    let e = BarConfig::from_text("[quick]\nglyph = \"ab\"").unwrap_err();
    assert!(e.contains("quick.glyph"), "{e}");
    assert!(BarConfig::from_text("[quick]\nglyph = \"x\"").is_ok());
}

#[test]
fn quick_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (t, want) in [
        ("[quick]\nstep = 0", "quick.step 0 out of range 1 to 25"),
        ("[quick]\nstep = 26", "quick.step 26"),
        ("[quick]\nlock = [\" \"]", "a command's program is blank, line 2"),
        ("[quick]\nkeep_awake = { toggle = [\"\"] }", "a command's program is blank, line 2"),
        ("[quick]\nkeep_awake = { state = \"file:/run/x\" }", "quick.keep_awake.state without a toggle"),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"pid:12\" }",
            "quick.night_light.state: expected \"\", \"file:<path>\" or \"process:<name>\"",
        ),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"file:relative/x\" }",
            "quick.night_light.state: the file must be an absolute path",
        ),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"file:\" }", "the file must be an absolute path"),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"process:\" }", "quick.night_light.state: a process name is 1 to 15 bytes"),
        ("[quick]\nnight_light = { toggle = [\"x\"], state = \"process:a/b\" }", "quick.night_light.state: a process name has no '/'"),
        (
            "[quick]\nnight_light = { toggle = [\"x\"], state = \"file:/run/a\\nb\" }",
            "quick.night_light.state: the file path holds a control character: \"/run/a\\nb\"",
        ),
        ("[quick]\nlogout = [\"fake-logout\", \"a\\u0000b\"]", "an argument of a command holds a NUL, line 2"),
        ("[quick]\nkeep_awake = { toggle = [\"x\\u0000\"] }", "an argument of a command holds a NUL, line 2"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[quick]\nstep = 300").is_err(), "not a u8");
    assert!(err("[quick]\nsuspend = []").contains("suspend"), "unknown key refused: nothing sleeps from here");
    assert!(err("[quick]\nkeep_awake = { toggle = [\"x\"], every = 2 }").contains("every"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("quick", "[quick]\nstep = 0\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("quick.step")));
}

/// The kernel keeps 15 bytes of a process name (`/proc/<pid>/comm`):
/// "gammastep-indicator" reads "gammastep-indic" there, so a longer name could never match.
#[test]
fn a_process_state_longer_than_comm_is_refused() {
    let state = |name: &str| format!("[quick]\nnight_light = {{ toggle = [\"x\"], state = \"process:{name}\" }}\n");
    let e = BarConfig::from_text(&state("gammastep-indicator")).unwrap_err();
    assert!(e.contains("1 to 15 bytes") && e.contains("gammastep-indicator"), "{e}");
    assert!(BarConfig::from_text(&state("abcdefghijklmnop")).is_err(), "16 bytes");
    assert!(BarConfig::from_text(&state("gammastep-indic")).is_ok(), "15 bytes");
}

#[test]
fn the_quick_panels_until_time_is_read_and_checked() {
    assert_eq!(QuickConfig::default().dnd_until_hm(), (8, 0));
    let unchecked = QuickConfig { dnd_until: "nonsense".into(), ..QuickConfig::default() };
    assert_eq!(unchecked.dnd_until_hm(), (8, 0), "a text the check would refuse falls back to 8:00");
    let other = QuickConfig { dnd_until: "21:15".into(), ..QuickConfig::default() };
    assert_eq!(other.dnd_until_hm(), (21, 15));
    let c = BarConfig::from_text("[quick]\ndnd_until = \"7:30\"\n").unwrap();
    assert_eq!(c.quick.dnd_until_hm(), (7, 30));
    for bad in ["24:00", "8h", ""] {
        let e = BarConfig::from_text(&format!("[quick]\ndnd_until = \"{bad}\"\n")).unwrap_err();
        assert!(e.contains("quick.dnd_until"), "{bad:?}: {e}");
    }
}

#[test]
fn the_kbd_backlight_and_airplane_keys_default_parse_and_refuse_a_relative_dir() {
    let d = QuickConfig::default();
    assert!(d.kbd_backlight, "on by default (still hidden without a device)");
    assert_eq!(d.kbd_backlight_dir, PathBuf::from("/sys/class/leds"));
    assert!(d.airplane, "on by default (still hidden without a radio)");
    assert_eq!(d.rfkill_dir, PathBuf::from("/sys/class/rfkill"));
    let c = BarConfig::from_text("[quick]\nkbd_backlight = false\nkbd_backlight_dir = \"/tmp/leds\"\n").unwrap();
    assert!(!c.quick.kbd_backlight);
    assert_eq!(c.quick.kbd_backlight_dir, PathBuf::from("/tmp/leds"));
    let c = BarConfig::from_text("[quick]\nairplane = false\nrfkill_dir = \"/tmp/rfkill\"\n").unwrap();
    assert!(!c.quick.airplane);
    assert_eq!(c.quick.rfkill_dir, PathBuf::from("/tmp/rfkill"));
    for (text, want) in [
        ("[quick]\nkbd_backlight_dir = \"leds\"\n", "quick.kbd_backlight_dir must be an absolute path"),
        ("[quick]\nrfkill_dir = \"rfkill\"\n", "quick.rfkill_dir must be an absolute path"),
    ] {
        let err = BarConfig::from_text(text).unwrap_err();
        assert!(err.contains(want), "{err}");
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn cmd(words: &[&'static str]) -> Option<Argv> {
    Some(Argv::fixed(words))
}
