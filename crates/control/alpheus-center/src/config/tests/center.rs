//! Tests of `config.toml`'s reading.

use crate::config::*;
use alpheus_common::temp_path::TempPath;
use std::path::Path;

fn file(name: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("cfg-{name}")).below("config.toml");
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn a_fifo_config_toml_is_unreadable() {
    let dir = TempPath::dir("config-toml-fifo");
    let path = dir.join("config.toml");
    alpheus_common::temp_path::mkfifo(&path);
    let message = alpheus_common::temp_path::promptly(move || Config::load(&path).1).unwrap();
    assert!(message.starts_with("config.toml unreadable:"), "{message}");
}

#[test]
fn absent_gives_the_defaults_with_no_message() {
    let (c, w) = Config::load(Path::new("/nonexistent/alpheus/config.toml"));
    assert_eq!(c, Config::default());
    assert_eq!(w, None);
    assert_eq!(c.commands.mixer.as_slice(), ["wiremix"]);
    assert_eq!(c.commands.connections.as_slice(), ["nmtui-edit"]);
    assert!(!c.keys.dvorak_nav);
}

#[test]
fn partial_file() {
    let p =
        file("partial", "[commands]\nmixer = [\"pavucontrol\"]\n\n[keys]\ndvorak_nav = true\n\n[keys.bindings]\npalette = [\"ctrl+k\"]\n");
    let (c, w) = Config::load(&p);
    assert_eq!(w, None);
    assert_eq!(c.commands.mixer.as_slice(), ["pavucontrol"]);
    assert_eq!(c.commands.network.as_slice(), ["nmtui"]);
    assert!(c.keys.dvorak_nav);
    assert_eq!(c.keys.bindings["palette"], vec!["ctrl+k"]);
}

#[test]
fn invalid_gives_the_defaults_and_a_message() {
    let (c, w) = Config::load(&file("invalid", "[commands\nmixer = 3"));
    assert_eq!(c, Config::default());
    let w = w.unwrap();
    assert!(w.starts_with("invalid config.toml"), "{w}");
    assert!(w.contains("expected"), "{w}");
}

#[test]
fn diagnostics_defaults_and_bounds() {
    let (c, w) = Config::load(Path::new("/nonexistent/alpheus/config.toml"));
    assert_eq!(w, None);
    assert_eq!(c.diagnostics.copy, Some(alpheus_common::exec::argv::Argv::fixed(&["wl-copy"])));
    assert!(c.diagnostics.system_actions);
    assert_eq!((c.diagnostics.restart_loop, c.diagnostics.journal_lines), (3, 500));
    assert!(c.diagnostics.checks.is_empty());

    let (c, w) = Config::load(&file(
        "diag-ok",
        "[diagnostics]\ncopy = []\nsystem_actions = false\nrestart_loop = 1000\njournal_lines = 5000\n\n[[diagnostics.checks]]\nname = \"One hypridle\"\nrun = [\"true\"]\nfix = \"pkill -x hypridle\"\n\n[[diagnostics.checks]]\nname = \"No fix\"\nrun = [\"true\"]\n",
    ));
    assert_eq!(w, None);
    assert!(c.diagnostics.copy.is_none() && !c.diagnostics.system_actions);
    assert_eq!((c.diagnostics.restart_loop, c.diagnostics.journal_lines), (1000, 5000));
    assert_eq!(c.diagnostics.checks.len(), 2);
    assert_eq!(c.diagnostics.checks[1].fix, None);

    for bad in ["restart_loop = 0", "restart_loop = 1001", "journal_lines = 0", "journal_lines = 5001"] {
        let (c, w) = Config::load(&file("diag-range", &format!("[diagnostics]\n{bad}\n")));
        assert_eq!((c.diagnostics.restart_loop, c.diagnostics.journal_lines), (3, 500), "{bad}");
        assert!(w.unwrap().contains("[diagnostics]"), "{bad}");
    }
    // One bad value does not reset the others.
    let (c, w) = Config::load(&file("diag-one", "[diagnostics]\nrestart_loop = 0\njournal_lines = 20\n"));
    assert_eq!((c.diagnostics.restart_loop, c.diagnostics.journal_lines), (3, 20));
    assert!(w.is_some());
}

#[test]
fn bad_and_surplus_checks_are_dropped_with_a_warning() {
    let one = |name: &str, run: &str| format!("[[diagnostics.checks]]\nname = {name}\nrun = {run}\n\n");
    let long = format!("\"{}\"", "n".repeat(41));
    let text = [
        one("\"\"", "[\"x\"]"),
        one(&long, "[\"x\"]"),
        one("\"tab\\there\"", "[\"x\"]"),
        one("\"bidi\\u202Ename\"", "[\"x\"]"),
        one("\"empty run\"", "[]"),
        one("\"fine\"", "[\"x\"]"),
    ]
    .concat();
    let (c, w) = Config::load(&file("diag-checks", &text));
    assert_eq!(c.diagnostics.checks.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["fine"]);
    assert!(w.is_some());
    let nine: String = (0..9).map(|i| one(&format!("\"c{i}\""), "[\"x\"]")).collect();
    let (c, w) = Config::load(&file("diag-nine", &nine));
    assert_eq!(c.diagnostics.checks.len(), 8);
    assert!(w.unwrap().contains("8"));
    let fix = format!("[[diagnostics.checks]]\nname = \"a\"\nrun = [\"x\"]\nfix = \"{}\"\n", "f".repeat(201));
    assert!(Config::load(&file("diag-fix", &fix)).0.diagnostics.checks.is_empty());
}

#[test]
fn unknown_diagnostics_keys_are_rejected() {
    let (c, w) = Config::load(&file("diag-unknown", "[diagnostics]\ncpoy = []\n"));
    assert_eq!(c, Config::default());
    assert!(w.unwrap().contains("cpoy"));
}

#[test]
fn unknown_field_reported() {
    let (_, w) = Config::load(&file("unknown", "[commandes]\nmixer = [\"x\"]\n"));
    let w = w.unwrap();
    assert!(w.contains("commandes"), "{w}");
}
