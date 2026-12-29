//! What `launcher.toml`'s terminals and the center's reading of `bar.toml` refuse of a command.

use crate::config::terminals::{Terminals, launcher_terminals};
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::temp_path::TempPath;

const BLANK: &str = "a command's program is blank";
const NUL: &str = "an argument of a command holds a NUL";
const EMPTY: &str = "a command is empty (expected: a list such as [program, argument])";

fn file(name: &str, toml: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("argv-{name}")).below(toml);
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn the_center_refuses_a_blank_or_nul_session_command_like_the_daemon() {
    for key in ["lock", "logout", "reboot", "poweroff"] {
        let at = |v: &str| SessionCommands::from_text(&format!("[quick]\n{key} = {v}\n")).unwrap_err();
        assert_eq!(at("[\" \"]"), format!("{BLANK}, line 2"), "{key}");
        assert_eq!(at("[\"x\", \"a\\u0000\"]"), format!("{NUL}, line 2"), "{key}");
    }
    let toggle = |v: &str| SessionCommands::from_text(&format!("[quick]\nnight_light = {{ toggle = {v} }}\n")).unwrap_err();
    assert_eq!(toggle("[\" \"]"), format!("{BLANK}, line 2"));
    let row = SessionCommands::from_text("[[power.entry]]\nname = \"a\"\nrun = []\n").unwrap_err();
    assert_eq!(row, format!("{EMPTY}, line 3"));
}

#[test]
fn an_empty_list_turns_a_session_command_off() {
    let c = SessionCommands::from_text("[quick]\nlock = []\nlogout = [\"leave\"]\n").unwrap();
    assert!(!c.shows(PowerAction::Lock) && c.shows(PowerAction::Logout));
    assert!(c.shows(PowerAction::Reboot), "absent: the default");
    assert!(SessionCommands::from_text("[quick]\nkeep_awake = { toggle = [] }\n").unwrap().keep_awake.is_none());
}

#[test]
fn a_terminal_with_a_nul_falls_back_on_the_default() {
    let (t, w) = launcher_terminals(&file("term", "launcher.toml", "terminal = [\"kitty\", \"a\\u0000\"]\n"));
    assert_eq!(t, Terminals::default());
    assert_eq!(w.as_deref(), Some("launcher.toml: invalid terminal, defaults used"));
}
