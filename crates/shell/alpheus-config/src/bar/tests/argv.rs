//! What `bar.toml` refuses of a session, toggle or power menu command, and what turns one off.

use crate::bar::bar_config::BarConfig;

const BLANK: &str = "a command's program is blank";

#[test]
fn a_blank_or_nul_session_command_refuses_the_file_with_its_line() {
    for key in ["lock", "logout", "reboot", "poweroff"] {
        let at = |v: &str| BarConfig::from_text(&format!("[quick]\n{key} = {v}\n")).unwrap_err();
        assert_eq!(at("[\" \"]"), format!("{BLANK}, line 2"), "{key}");
        assert_eq!(at("[\"x\", \"a\\u0000\"]"), "an argument of a command holds a NUL, line 2", "{key}");
    }
    for key in ["keep_awake", "night_light"] {
        let e = BarConfig::from_text(&format!("[quick.{key}]\ntoggle = [\"\"]\n")).unwrap_err();
        assert_eq!(e, format!("{BLANK}, line 2"), "{key}");
    }
    let row = BarConfig::from_text("[[power.entry]]\nname = \"a\"\nrun = [\" \"]\n").unwrap_err();
    assert_eq!(row, format!("{BLANK}, line 3"));
    assert!(BarConfig::from_text("[[power.entry]]\nname = \"a\"\nrun = []\n").unwrap_err().starts_with("a command is empty"));
}

#[test]
fn an_empty_list_turns_a_command_off_and_its_state_is_then_refused() {
    let c = BarConfig::from_text("[quick]\nlock = []\nlogout = []\nreboot = []\npoweroff = []\n").unwrap();
    assert!(!c.quick.any_session_command());
    assert!(BarConfig::from_text("[quick]\nlogout = []\n").unwrap().quick.any_session_command(), "absent: the defaults");
    let e = BarConfig::from_text("[quick]\nnight_light = { toggle = [], state = \"file:/x\" }\n").unwrap_err();
    assert!(e.starts_with("quick.night_light.state without a toggle"), "{e}");
}
