use crate::launcher::file_action_config::FileActionConfig;
use crate::launcher::files_config::FilesConfig;
use crate::launcher::launcher_config::LauncherConfig;
use std::fmt::Write as _;

fn actions(n: usize) -> String {
    (0..n).fold(String::new(), |mut out, i| {
        let _ = write!(out, "[[file_actions]]\nname = \"A{i}\"\nrun = [\"x\", \"{{path}}\"]\n");
        out
    })
}

#[test]
fn defaults() {
    let c = LauncherConfig::from_text("").unwrap();
    assert_eq!(c.files, FilesConfig { recent_files: 500, query_history: 0, actions: vec![] });
    assert_eq!(c.prefixes.files, "~");
    assert_eq!(c.files, FilesConfig::default());
    assert!(c.files.on());
}

#[test]
fn the_spec_example_parses() {
    let text = "recent_files = 500\nquery_history = 0\n[prefixes]\nfiles = \"~\"\n\
        [[file_actions]]\nname = \"Send to phone\"\nrun = [\"kdeconnect-cli\", \"--share\", \"{path}\", \"-n\", \"phone\"]\n";
    let c = LauncherConfig::from_text(text).unwrap();
    assert_eq!(
        c.files.actions,
        vec![FileActionConfig {
            name: "Send to phone".into(),
            run: alpheus_common::exec::argv::Argv::fixed(&["kdeconnect-cli", "--share", "{path}", "-n", "phone"]),
        }]
    );
}

#[test]
fn errors_name_the_key() {
    let ten = actions(10);
    let twice = "[[file_actions]]\nname = \"A\"\nrun = [\"x\", \"{path}\"]\n[[file_actions]]\nname = \"A\"\nrun = [\"x\", \"{path}\"]\n";
    let long = format!("[[file_actions]]\nname = \"{}\"\nrun = [\"x\", \"{{path}}\"]\n", "n".repeat(33));
    for (text, want) in [
        ("recent_files = 2001", "recent_files 2001 out of range 0 to 2000"),
        ("query_history = 201", "query_history 201 out of range 0 to 200"),
        (ten.as_str(), "file_actions: 10 configured, at most 9"),
        ("[[file_actions]]\nname = \"\"\nrun = [\"x\", \"{path}\"]\n", "file_actions[0].name must be 1 to 32 characters"),
        (long.as_str(), "file_actions[0].name must be 1 to 32 characters"),
        (twice, "file_actions[1].name \"A\" is used twice"),
        ("[[file_actions]]\nname = \"A\"\nrun = []\n", "a command is empty (expected: a list such as [program, argument]), line 3"),
        (
            "[[file_actions]]\nname = \"A\"\nrun = [\"x\", \"--to\", \"phone\"]\n",
            "file_actions[0].run must hold {path}, {uri}, {name} or {dir} as a whole argument",
        ),
        (
            "[[file_actions]]\nname = \"A\"\nrun = [\"x\", \"--file={path}\"]\n",
            "file_actions[0].run must hold {path}, {uri}, {name} or {dir} as a whole argument",
        ),
        ("[[file_actions]]\nname = \"A\"\nrun = [\"{path}\"]\n", "file_actions[0].run[0] (the program) must not be a placeholder"),
        ("[prefixes]\nfiles = \" ~\"", "prefixes.files starts with a space"),
    ] {
        assert_eq!(LauncherConfig::from_text(text).unwrap_err(), want, "{text:?}");
    }
}

#[test]
fn the_limits_themselves_are_accepted() {
    for text in ["recent_files = 2000", "recent_files = 0", "query_history = 200", &actions(9)] {
        assert!(LauncherConfig::from_text(text).is_ok(), "{text}");
    }
}

#[test]
fn a_default_files_prefix_that_clashes_gives_way_with_a_note() {
    let c = LauncherConfig::from_text("[prefixes]\ncommands = \"~\"\n").unwrap();
    assert_eq!(c.prefixes.files, "");
    assert_eq!(c.prefixes.commands, "~");
    let about: Vec<_> = c.notes.iter().filter(|n| n.contains("prefixes.files = \"\"")).collect();
    assert_eq!(about.len(), 1, "{:?}", c.notes);
    // An empty prefix is off and clashes with nothing: `~` stays.
    for text in ["[prefixes]\ntools = \"\"\n", "[prefixes]\ncommands = \"/\"\n"] {
        let c = LauncherConfig::from_text(text).unwrap();
        assert_eq!(c.prefixes.files, "~", "{text:?}");
        assert!(!c.notes.iter().any(|n| n.contains("prefixes.files")), "{text:?}: {:?}", c.notes);
    }
}

#[test]
fn an_explicit_files_prefix_that_clashes_is_refused() {
    let e = LauncherConfig::from_text("[prefixes]\ncommands = \"~\"\nfiles = \"~\"\n").unwrap_err();
    assert!(e.contains("prefixes.commands") && e.contains("prefixes.files"), "{e}");
}

#[test]
fn an_empty_files_prefix_is_off_and_clashes_with_nothing() {
    let c = LauncherConfig::from_text("[prefixes]\nfiles = \"\"\n").unwrap();
    assert_eq!(c.prefixes.files, "");
    assert!(c.notes.is_empty());
}

#[test]
fn zero_turns_files_off() {
    assert!(!LauncherConfig::from_text("recent_files = 0").unwrap().files.on());
}
