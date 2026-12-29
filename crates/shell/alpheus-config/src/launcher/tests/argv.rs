//! Tests of launcher.toml's commands: each is checked where the file is read.

use crate::launcher::launcher_config::LauncherConfig;

const BLANK: &str = "a command's program is blank";
const NUL: &str = "an argument of a command holds a NUL";
const EMPTY: &str = "a command is empty";
const NOT_A_LIST: &str = "a command is a list of strings";

/// A file holding `command` as the command of each key in turn, on its last line.
fn files(command: &str) -> [(&'static str, String); 13] {
    let entry = "[[tools.entry]]\nname = \"a\"\n";
    let source = "[[sources]]\nname = \"a\"\n";
    let action = "[[file_actions]]\nname = \"a\"\n";
    [
        ("terminal", format!("terminal = {command}")),
        ("terminal_hold", format!("terminal_hold = {command}")),
        ("focus", format!("focus = {command}")),
        ("copy", format!("copy = {command}")),
        ("open", format!("open = {command}")),
        ("type", format!("type = {command}")),
        ("file_actions.run", format!("{action}run = {command}")),
        ("sources.list", format!("{source}run = [\"x\", \"{{line}}\"]\nlist = {command}")),
        ("sources.run", format!("{source}list = [\"x\"]\nrun = {command}")),
        ("tools.reload", format!("[tools]\nreload = {command}")),
        ("tools.builtin.usb_reset", format!("[tools.builtin]\nusb_reset = {command}")),
        ("tools.entry.run", format!("{entry}run = {command}")),
        ("wallpaper.then", format!("[wallpaper]\nthen = {command}")),
    ]
}

/// The two commands of an entry that are not its `run`.
fn entry_reads(command: &str) -> [(&'static str, String); 2] {
    let entry = "[[tools.entry]]\nname = \"a\"\nrun = [\"x\"]\n";
    [("state", format!("{entry}state = {command}")), ("choices_cmd", format!("{entry}choices_cmd = {command}"))]
}

fn refused(command: &str, word: &str) {
    for (key, text) in files(command).into_iter().chain(entry_reads(command)) {
        let e = LauncherConfig::from_text(&text).unwrap_err();
        let line = format!(", line {}", text.lines().count());
        assert!(e.contains(word) && e.ends_with(&line), "{key}: {e}");
    }
}

#[test]
fn a_blank_program_is_refused_everywhere_with_the_line() {
    refused("[\" \", \"secret\"]", BLANK);
}

#[test]
fn a_nul_is_refused_everywhere() {
    refused("[\"x\", \"secret\\u0000\"]", NUL);
}

#[test]
fn a_command_written_as_a_string_is_never_quoted() {
    for (key, text) in files("\"secret --token x\"").into_iter().chain(entry_reads("\"secret\"")) {
        let e = LauncherConfig::from_text(&text).unwrap_err();
        assert!(e.contains(NOT_A_LIST) && !e.contains("secret") && !e.contains("token"), "{key}: {e}");
    }
}

#[test]
fn an_empty_list_is_refused_where_a_command_is_needed() {
    for (key, text) in files("[]") {
        if matches!(key, "terminal" | "terminal_hold" | "focus" | "file_actions.run" | "sources.list" | "sources.run" | "tools.entry.run") {
            let e = LauncherConfig::from_text(&text).unwrap_err();
            assert!(e.contains(EMPTY), "{key}: {e}");
        }
    }
}

#[test]
fn an_empty_list_turns_off_what_may_be_off() {
    let text = "copy = []\nopen = []\ntype = []\n[tools]\nreload = []\n[tools.builtin]\nusb_reset = []\n\
        [[tools.entry]]\nname = \"a\"\nrun = [\"x\"]\nstate = []\nchoices_cmd = []\n[wallpaper]\nthen = []\n";
    let c = LauncherConfig::from_text(text).unwrap();
    assert!(c.copy.is_none() && c.open.is_none() && c.type_argv.is_none());
    assert!(c.tools.reload.is_none() && c.tools.builtin.usb_reset.is_none());
    assert!(c.tools.entries[0].state.is_none() && c.tools.entries[0].choices_cmd.is_none());
    assert!(c.wallpaper.then.is_none());
}

#[test]
fn an_entry_without_a_run_is_refused() {
    let e = LauncherConfig::from_text("[[tools.entry]]\nname = \"a\"\n").unwrap_err();
    assert!(e.contains("missing field `run`"), "{e}");
}
