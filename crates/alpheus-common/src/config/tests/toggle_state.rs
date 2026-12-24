//! Tests of a toggle's state.

use crate::config::toggle_state::*;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

fn tree(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-{}-quick-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A fake /proc: numeric entries with their comm, and entries the scan must skip.
fn fake_proc(root: &Path) {
    for (pid, comm) in [("1", "systemd\n"), ("4242", "hyprsunset\n"), ("77", "foot\n")] {
        fs::create_dir_all(root.join(pid)).unwrap();
        fs::write(root.join(pid).join("comm"), comm).unwrap();
    }
    fs::create_dir_all(root.join("self")).unwrap();
    fs::write(root.join("self").join("comm"), "wlsunset\n").unwrap();
    fs::write(root.join("uptime"), "1.0 2.0\n").unwrap();
}

fn none(_: &str) -> Option<OsString> {
    None
}

#[test]
fn a_process_state_is_on_while_one_runs() {
    let root = tree("proc");
    fake_proc(&root);
    assert_eq!(read("process:hyprsunset", &root, &none), Some(true));
    assert_eq!(read("process:wlsunset", &root, &none), Some(false), "only numeric entries are processes");
    assert_eq!(read("process:hyprsun", &root, &none), Some(false), "the whole name");
    assert!(!scan(&root, "hyprsunset", 0), "the scan stops at its limit");
    assert_eq!(read("process:hyprsunset", &root.join("missing"), &none), Some(false), "no /proc: not running");
    let _ = fs::remove_dir_all(&root);
}

/// An empty variable counts as unset, and a path that is not absolute has no expansion.
#[test]
fn an_empty_variable_is_unset_and_a_relative_path_is_not_expanded() {
    let empty = |_: &str| Some(OsString::new());
    assert_eq!(expand("$XDG_RUNTIME_DIR/flag", &empty), None);
    assert_eq!(expand("~/flag", &empty), None);
    assert_eq!(expand("relative/flag", &none), None);
    assert_eq!(expand("/abs/flag", &none), Some(PathBuf::from("/abs/flag")));
}

/// `/proc` entries that are not processes (an empty name, `self`, `12a`, a name that is not text)
/// are skipped.
#[test]
fn only_a_name_of_digits_is_a_process_id() {
    use std::os::unix::ffi::OsStrExt;
    assert!(is_process_id(OsStr::new("4242")));
    assert!(!is_process_id(OsStr::new("")));
    assert!(!is_process_id(OsStr::new("self")));
    assert!(!is_process_id(OsStr::new("12a")));
    assert!(!is_process_id(OsStr::from_bytes(b"\xff12")));
}

/// Entries that are not processes do not end the scan: with 25 of them created before the
/// process and 25 after, the process is found whether the directory lists them in creation
/// order, in reverse, or (not controlled here) in some other order.
#[test]
fn entries_that_are_not_processes_do_not_end_the_scan() {
    let root = tree("skipped");
    for i in 0..25 {
        fs::write(root.join(format!("note{i}")), "").unwrap();
    }
    fs::create_dir_all(root.join("7")).unwrap();
    fs::write(root.join("7").join("comm"), "foot\n").unwrap();
    for i in 25..50 {
        fs::write(root.join(format!("note{i}")), "").unwrap();
    }
    assert!(scan(&root, "foot", MAX_PROC_ENTRIES));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_file_state_is_on_while_it_exists_and_expands_the_runtime_dir_and_home() {
    let (runtime, home) = (tree("runtime"), tree("home"));
    let env = |k: &str| match k {
        "XDG_RUNTIME_DIR" => Some(runtime.clone().into_os_string()),
        "HOME" => Some(home.clone().into_os_string()),
        _ => None,
    };
    let flag = "file:$XDG_RUNTIME_DIR/garder-eveille";
    assert_eq!(read(flag, &home, &env), Some(false));
    fs::write(runtime.join("garder-eveille"), "").unwrap();
    assert_eq!(read(flag, &home, &env), Some(true));
    fs::create_dir_all(home.join(".cache")).unwrap();
    fs::write(home.join(".cache/night"), "").unwrap();
    assert_eq!(read("file:~/.cache/night", &home, &env), Some(true));
    assert_eq!(read(&format!("file:{}", runtime.join("garder-eveille").display()), &home, &env), Some(true), "an absolute path");
    assert_eq!(read("", &home, &env), None, "unknown: ·");
    assert_eq!(read(flag, &home, &none), None, "the variable unset: unknown, never a guess");
    assert_eq!(read("pid:1", &home, &env), None, "not a form: unknown");
    let _ = fs::remove_dir_all(&runtime);
    let _ = fs::remove_dir_all(&home);
}

/// A file whose existence cannot be told (here ENOTDIR: a parent is a plain file) is unknown
/// (`·`), never "off"; only a missing file is.
#[test]
fn an_unreadable_file_state_is_unknown_never_off() {
    let root = tree("unreadable");
    fs::write(root.join("plain"), "").unwrap();
    assert_eq!(read(&format!("file:{}", root.join("plain/flag").display()), &root, &none), None, "cannot tell: ·");
    assert_eq!(read(&format!("file:{}", root.join("missing").display()), &root, &none), Some(false), "missing: off");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn state_forms_are_read() {
    assert_eq!(state_form(""), Ok(StateForm::Unknown));
    assert_eq!(state_form("file:/run/user/1000/flag"), Ok(StateForm::File("/run/user/1000/flag".into())));
    assert_eq!(state_form("file:~/.cache/flag"), Ok(StateForm::File("~/.cache/flag".into())));
    assert_eq!(state_form("file:$XDG_RUNTIME_DIR/garder-eveille"), Ok(StateForm::File("$XDG_RUNTIME_DIR/garder-eveille".into())));
    assert_eq!(state_form("process:hyprsunset"), Ok(StateForm::Process("hyprsunset".into())));
    assert!(state_form("file:$HOME/x").is_err(), "only $XDG_RUNTIME_DIR and ~ are expanded");
    assert!(state_form("File:/x").is_err(), "the prefixes are exact");
    assert!(state_form("process:a\u{7}").is_err(), "no control character");
}
