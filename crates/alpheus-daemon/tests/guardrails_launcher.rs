//! The launcher's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use alpheus_common::exec::fake::FakeExecutor;
use alpheus_daemon::features::launcher::config::LauncherConfig;
use alpheus_daemon::features::launcher::history::History;
use alpheus_daemon::features::launcher::model::{Activation, Launcher, Outcome};
use alpheus_daemon::features::launcher::run::{Done, RunContext, Spawner, perform, type_text};
use alpheus_daemon::keys::Key;
use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{function_body, panicking_index, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, files_under};

/// The text of one production file of `src/`, by its path under it.
fn file(name: &str) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = files_under(&src).into_iter().find(|(p, _)| p.strip_prefix(&src).is_ok_and(|r| r == Path::new(name)));
    found.unwrap_or_else(|| panic!("{name}")).1
}

/// The calculator's evaluator runs on each keystroke of the launcher's
/// query and must never panic, whatever is typed. Production code only.
#[test]
fn the_calculator_has_no_panicking_path() {
    let list = ["features/launcher/calc.rs", "features/launcher/calc/units.rs", "hooks/mod.rs", "hooks/app.rs"];
    for folder in ["features/launcher/calc", "hooks"] {
        assert_listed(&list, folder, &[]);
    }
    for name in list {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
}

/// Launcher 2: the prefix parser runs on each keystroke and must never panic, and the query text
/// it sees is never logged. Production code only.
#[test]
fn the_launcher_prefixes_have_no_panicking_path_and_log_nothing() {
    let list = [
        "features/launcher/prefix.rs",
        "features/launcher/symbols.rs",
        "features/launcher/symbols/tables/emoji.rs",
        "features/launcher/symbols/tables/emoji_fr.rs",
        "features/launcher/symbols/tables/unicode.rs",
        "features/launcher/symbols/tables/unicode_fr.rs",
        "features/launcher/symbols/tables/nerd.rs",
        "features/launcher/symbols/fold.rs",
        "features/launcher/symbols/line.rs",
        "features/launcher/symbols/tables.rs",
        "features/launcher/symbols/rank.rs",
        "features/launcher/symbols/tone.rs",
    ];
    assert_listed(&list, "features/launcher/symbols", &[]);
    for name in list {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for p in ["log(", "log::write", "crate::log"] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
}

/// A typed symbol goes to a program that types into the focused window: the box must be gone by
/// then, or the keys would land in its own field. The `Done::Type` arm hands over to
/// `type_after_close`, which closes the launcher, sends the close to the compositor, then types.
#[test]
fn the_box_closes_before_the_symbol_is_typed() {
    let prod = production_code_without_comments(&file("features/launcher/surface.rs"));
    let arm = prod.split("Ok(Done::Type {").nth(1).expect("the Done::Type arm of launcher_outcome_inner");
    let arm = arm.split("Ok(Done::").next().unwrap_or(arm);
    assert!(arm.contains("type_after_close("), "the arm hands the symbol to type_after_close");
    assert!(!arm.contains("type_text(") && !arm.contains("type_recorded("), "the arm types nothing itself");
    assert!(function_body(&prod, "fn launcher_outcome_inner(").contains("Done::Type"), "the arm is in launcher_outcome_inner");
    let outcome = production_code_without_comments(&file("features/launcher/surface/outcome.rs"));
    let body = function_body(&outcome, "fn type_after_close(");
    let close = body.find("launcher_close(").expect("it closes the launcher");
    let flush = body.find("flush(").expect("it sends the close before typing");
    let typed = body.find("type_recorded(").expect("it types the symbol");
    assert!(close < flush && flush < typed, "launcher_close, then the flush, then the typing");
}

/// Launcher 2: Shift+Enter on an emoji row with `type` set hands the glue the `type` argv unchanged
/// and the symbol; `type_text` then makes one call, the program alone, the symbol on its input only
/// (never in argv, never in a scope). `perform` itself spawns nothing.
#[test]
fn typing_a_symbol_keeps_the_copy_rule() {
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("alpheus-guardrail-type-{}", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("wtype"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin.join("wtype"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let dirs = [bin.clone()];
    let config = LauncherConfig { type_argv: vec!["wtype".into(), "-".into()], ..LauncherConfig::default() };
    for spawner in [Spawner::SystemdScope, Spawner::Detached] {
        let mut l = Launcher::for_apps(config.clone(), vec![], History::empty(200), 1_800_000_000);
        for c in ":grinning face".chars() {
            l.key(Key::Char(c));
        }
        let Outcome::Activate(a) = l.key(Key::ShiftEnter) else { panic!("Shift+Enter on an emoji row activates nothing") };
        let fake = FakeExecutor::new();
        fake.ok("wtype -", "");
        let ctx = RunContext { exec: &fake, spawner, history_path: None, path_dirs: &dirs };
        let Ok(Done::Type { argv, text, .. }) = perform(&mut l, a, &ctx) else { panic!("{spawner:?}: not a Type") };
        assert!(fake.calls().is_empty(), "{spawner:?}: perform spawns nothing, the box closes first");
        assert_eq!(argv, config.type_argv, "the argv is `type` unchanged");
        assert_eq!(text, "\u{1f600}");
        type_text(&fake, &argv, &text);
        assert_eq!(fake.calls(), ["wtype -"], "{spawner:?}: one call, the program alone: no scope, no shell, no symbol in argv");
        assert_eq!(fake.inputs(), [("wtype -".to_string(), text.into_bytes())]);
    }
    std::fs::remove_dir_all(&bin).unwrap();
}

/// A clipboard history row spawns nothing from the launcher: `perform` refuses it (the app copies
/// from its own history first), and no key or click on the rows reaches an executor.
#[test]
fn a_clipboard_row_spawns_nothing_from_the_launcher() {
    use alpheus_daemon::clipboard::history::ClipRow;
    let rows = || {
        (0..3).map(|i| ClipRow { id: i, preview: format!("row {i}"), first: format!("row {i}"), more_lines: 0, pinned: i == 0 }).collect()
    };
    let fake = FakeExecutor::new();
    let ctx = RunContext { exec: &fake, spawner: Spawner::Detached, history_path: None, path_dirs: &[] };
    for secondary in [false, true] {
        for i in 0..4 {
            let mut l = Launcher::for_clipboard(LauncherConfig::default(), rows());
            let o = l.click(i, secondary);
            if let Outcome::Activate(a) = o {
                assert!(matches!(a, Activation::Clip { .. }), "{a:?}");
                assert!(perform(&mut l, a, &ctx).is_err(), "perform refuses a history row");
            }
        }
    }
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
}

/// The launcher socket: bound in exactly one place, its file
/// name only ever built by `launcher_ipc::socket_path` (never spelled out,
/// so it cannot drift between the daemon and alpheus-launch).
#[test]
fn the_launcher_socket_is_bound_only_in_socket_rs() {
    let mut binds = 0;
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (p, t) in files_under(&src).into_iter().filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs")) {
        let name = p.strip_prefix(&src).expect("path outside src/").to_string_lossy().into_owned();
        let prod = production_code(&t);
        if prod.contains("UnixListener::bind") {
            assert_eq!(name, "features/launcher/socket.rs", "a listening socket bound in {name}");
            binds += prod.matches("UnixListener::bind").count();
        }
        assert!(!t.contains("alpheus-launcher.sock"), "socket name spelled out in {name}: use launcher_ipc::socket_path");
    }
    assert_eq!(binds, 1, "the launcher socket is bound once");
}

/// The recent files' pure parts (the xbel scanner, the mount table) read a file the user does not
/// control: no panicking path, no range slice, no log. Production code only.
#[test]
fn the_launcher_files_pure_parts_have_no_panicking_path_and_log_nothing() {
    let list = ["features/launcher/files/xbel.rs", "features/launcher/files/mounts.rs"];
    for name in list {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!(", "unreachable!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for p in ["log(", "log::write", "crate::log"] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for line in production_code_without_comments(&file(name)).lines() {
            assert_eq!(panicking_index(line), None, "{name}");
        }
    }
}

/// Every `log(` call of `code`, from `log(` to its closing parenthesis (strings aware).
fn log_statements(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("log(") {
        if code.get(..at).and_then(|b| b.chars().next_back()).is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let (mut in_str, mut escaped, mut depth, mut end) = (false, false, 0usize, code.len());
        for (i, c) in code.get(at..).unwrap_or("").char_indices() {
            match (in_str, escaped, c) {
                (true, true, _) => escaped = false,
                (true, false, '\\') => escaped = true,
                (true, false, '"') => in_str = false,
                (false, _, '"') => in_str = true,
                (false, _, '(') => depth += 1,
                (false, _, ')') => {
                    depth -= 1;
                    if depth == 0 {
                        end = at + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(code.get(at..end).unwrap_or("").to_string());
    }
    out
}

/// The files read logs four fixed words and nothing else: never a path, a file name or a query.
#[test]
fn the_launcher_files_log_fixed_words() {
    let fixed = ["launcher files: unreadable", "launcher files: too large"];
    let production = production_code_without_comments(&file("features/launcher/files/recent.rs"));
    let logs = log_statements(&production);
    assert!(!logs.is_empty());
    for l in &logs {
        assert!(fixed.iter().any(|w| *l == format!("log(\"{w}\")")), "not a fixed word: {l}");
    }
    assert!(!production.contains("format!("), "a formatted string in the files read");
    let leak = log_statements("log(&format!(\"launcher files: {}\", path))");
    assert!(!fixed.iter().any(|w| leak[0] == format!("log(\"{w}\")")), "the check bites on a leak");
}
