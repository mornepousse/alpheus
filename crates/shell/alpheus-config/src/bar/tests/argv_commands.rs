//! What `bar.toml` refuses of the commands the bar runs (hooks, shield, captures, bindings, actions,
//! workspaces), and what turns one off.

use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::commands::binding::Binding;

const BLANK: &str = "a command's program is blank";
const NUL: &str = "an argument of a command holds a NUL";
const EMPTY: &str = "a command is empty (expected: a list such as [program, argument])";

/// The section and key of every command here; `[]` turns it off unless it is in `REQUIRED`.
const COMMANDS: [(&str, &str); 23] = [
    ("hooks", "started"),
    ("hooks", "theme_mode"),
    ("hooks", "dnd"),
    ("hooks", "battery_charge"),
    ("hooks", "battery_level"),
    ("hooks", "power_profile"),
    ("hooks", "network"),
    ("hooks", "vpn"),
    ("hooks", "bluetooth"),
    ("hooks", "privacy"),
    ("hooks", "displays"),
    ("hooks", "shield"),
    ("hooks", "failed_units"),
    ("shield", "on"),
    ("shield", "off"),
    ("shield", "allow"),
    ("shield", "blocked"),
    ("captures", "annotate"),
    ("captures", "ocr"),
    ("captures", "record"),
    ("actions", "open_tab"),
    ("actions", "resources"),
    ("workspaces", "command"),
];
const REQUIRED: [(&str, &str); 2] = [("actions", "resources"), ("workspaces", "command")];

fn refusal(section: &str, key: &str, value: &str) -> String {
    BarConfig::from_text(&format!("[{section}]\n{key} = {value}\n")).unwrap_err()
}

#[test]
fn a_blank_or_nul_command_refuses_the_file_with_its_line() {
    for (section, key) in COMMANDS {
        assert_eq!(refusal(section, key, "[\" \"]"), format!("{BLANK}, line 2"), "{section}.{key}");
        assert_eq!(refusal(section, key, "[\"x\", \"a\\u0000\"]"), format!("{NUL}, line 2"), "{section}.{key}");
    }
}

#[test]
fn a_command_written_as_one_string_is_refused_without_its_value() {
    for (section, key) in COMMANDS {
        let e = refusal(section, key, "\"secret --token\"");
        assert_eq!(e, "a command is a list of strings, such as [program, argument], line 2", "{section}.{key}");
    }
}

#[test]
fn an_empty_list_turns_a_command_off_where_it_may_be() {
    for (section, key) in COMMANDS {
        let read = BarConfig::from_text(&format!("[{section}]\n{key} = []\n"));
        if REQUIRED.contains(&(section, key)) {
            assert_eq!(read.unwrap_err(), format!("{EMPTY}, line 2"), "{section}.{key}");
        } else {
            assert!(read.is_ok(), "{section}.{key}: {read:?}");
        }
    }
    let off = BarConfig::from_text("[actions]\nopen_tab = []\n[hooks]\ndnd = []\n[captures]\nocr = []\n").unwrap();
    assert_eq!((off.actions.open_tab, off.hooks.dnd, off.captures.ocr), (None, None, None));
}

#[test]
fn the_blocked_list_left_out_is_usbguard_s_and_empty_is_none() {
    let absent = BarConfig::from_text("[shield]\nflag = \"/x/f\"\n").unwrap();
    let blocked = absent.shield.blocked.expect("the default");
    assert_eq!(blocked.as_slice(), ["usbguard", "list-devices", "--blocked"]);
    let off = BarConfig::from_text("[shield]\nblocked = []\n").unwrap();
    assert_eq!(off.shield.blocked, None);
}

/// A bound button's command: the whole of `[bindings.volume] left`.
fn bound(value: &str) -> Result<Option<Binding>, String> {
    let c = BarConfig::from_text(&format!("[bindings.volume]\nleft = {value}\n"))?;
    Ok(c.bindings.get(&ModuleId::Volume).and_then(|b| b.left.clone()))
}

#[test]
fn a_bound_command_is_checked_at_the_reading() {
    assert!(matches!(bound("[\"a\", \"b\"]"), Ok(Some(Binding::Command(argv))) if argv.as_slice() == ["a", "b"]));
    assert_eq!(bound("[\" \"]").unwrap_err(), format!("{BLANK}, line 2"));
    assert_eq!(bound("[\"a\", \"\\u0000\"]").unwrap_err(), format!("{NUL}, line 2"));
    assert_eq!(bound("[\"a\", 1]").unwrap_err(), "every argument must be a string, line 2");
    assert_eq!(bound("[]").unwrap_err(), "a command is empty (use none to silence a button), line 2");
}

#[test]
fn a_bound_command_keeps_its_own_checks() {
    let long = format!("[{}]", ["\"a\""; 17].join(", "));
    assert_eq!(bound(&long).unwrap_err(), "bindings.volume.left: more than 16 arguments");
    let sleep = bound("[\"systemctl\", \"suspend\"]").unwrap_err();
    assert_eq!(sleep, "bindings.volume.left: a binding never puts the machine to sleep");
    let tab = bound("[\"a\", \"x{tab}\"]").unwrap_err();
    assert_eq!(tab, "bindings.volume.left: \"{tab}\" must be a whole argument");
}

#[test]
fn a_capture_and_a_shield_command_keep_their_placeholder_checks() {
    let e = refusal("captures", "ocr", "[\"tesseract\"]");
    assert_eq!(e, "captures.ocr: \"{file}\" must be there exactly once");
    let e = refusal("shield", "allow", "[\"a\"]");
    assert_eq!(e, "shield.allow: {id} must be a whole element, once");
}
