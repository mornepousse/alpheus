//! The launcher's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use alpheus_bar::launch::run::RunContext;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher::run::done::Done;
use alpheus_launcher::run::launch::Launch;
use alpheus_launcher::run::perform::perform;
use alpheus_launcher::run::typing::type_text;
use alpheus_launcher::state::activation::Activation;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher::state::outcome::Outcome;
use alpheus_launcher_kit::usage::history::History;
use alpheus_surface::keys::Key;
use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{both_bodies, call_texts, function_body, panicking_index, production_code, production_code_without_comments, without_comments};
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, assert_moved_listed};
#[path = "support/launcher_lists.rs"]
mod launcher_lists;
use launcher_lists::PREVIEW_PURE;

/// The text of one production file, by its name: its path under the daemon's `src/`, or
/// `<crate>/<path under its src/>` for a file of a moved crate (`alpheus-launcher-kit/calc/mod.rs`).
fn file(name: &str) -> String {
    let found = files::daemon_files().into_iter().find(|(p, _)| files::daemon_path(p) == name);
    found.unwrap_or_else(|| panic!("{name}")).1
}

/// The calculator's evaluator runs on each keystroke of the launcher's
/// query and must never panic, whatever is typed. Production code only.
#[test]
fn the_calculator_has_no_panicking_path() {
    let list = [
        "alpheus-launcher-kit/calc/mod.rs",
        "alpheus-launcher-kit/calc/answer.rs",
        "alpheus-launcher-kit/calc/arith.rs",
        "alpheus-launcher-kit/calc/calc_error.rs",
        "alpheus-launcher-kit/calc/evaluate.rs",
        "alpheus-launcher-kit/calc/units.rs",
        "features/hooks/mod.rs",
        "features/hooks/app.rs",
        "features/hooks/bt_change.rs",
        "features/hooks/capture_kind.rs",
        "features/hooks/event.rs",
        "features/hooks/fire.rs",
        "features/hooks/hook_id.rs",
        "features/hooks/vars.rs",
        "features/hooks/verdict.rs",
    ];
    assert_moved_listed(&list, "alpheus-launcher-kit/calc", &[]);
    assert_listed(&list, "features/hooks", &[]);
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
        "alpheus-launcher/prefix.rs",
        "alpheus-launcher-kit/symbols/mod.rs",
        "alpheus-launcher-kit/symbols/lookup.rs",
        "alpheus-launcher-kit/symbols/row.rs",
        "alpheus-launcher-kit/symbols/set.rs",
        "alpheus-launcher-kit/symbols/table.rs",
        "alpheus-launcher-kit/symbols/tables/emoji.rs",
        "alpheus-launcher-kit/symbols/tables/emoji_fr.rs",
        "alpheus-launcher-kit/symbols/tables/unicode.rs",
        "alpheus-launcher-kit/symbols/tables/unicode_fr.rs",
        "alpheus-launcher-kit/symbols/tables/nerd.rs",
        "alpheus-launcher-kit/symbols/fold.rs",
        "alpheus-launcher-kit/symbols/line.rs",
        "alpheus-launcher-kit/symbols/tables/mod.rs",
        "alpheus-launcher/matching/symbol_rank.rs",
        "alpheus-launcher-kit/symbols/tone.rs",
    ];
    assert_moved_listed(&list, "alpheus-launcher-kit/symbols", &[]);
    assert_moved_listed(&list, "alpheus-launcher/matching/symbol_rank.rs", &[]);
    for name in list {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for p in ["log(", "log::write", "alpheus_base::log"] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
}

/// A typed symbol goes to a program that types into the focused window: the box must be gone by
/// then, or the keys would land in its own field. The `Done::Type` arm hands over to
/// `type_after_close`, which closes the launcher, sends the close to the compositor, then types.
#[test]
fn the_box_closes_before_the_symbol_is_typed() {
    let prod = production_code_without_comments(&file("features/launcher/surface/open.rs"));
    let arm = prod.split("Ok(Done::Type {").nth(1).expect("the Done::Type arm of activate");
    let arm = arm.split("Ok(Done::").next().unwrap_or(arm);
    assert!(arm.contains("type_after_close("), "the arm hands the symbol to type_after_close");
    assert!(!arm.contains("type_text(") && !arm.contains("type_recorded("), "the arm types nothing itself");
    assert!(function_body(&prod, "fn activate(").contains("Done::Type"), "the arm is in activate");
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
        let ctx = Launch::new(RunContext { exec: &fake, spawner, path_dirs: &dirs }, None);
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
    use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
    let rows = || {
        (0..3).map(|i| ClipRow { id: i, preview: format!("row {i}"), first: format!("row {i}"), more_lines: 0, pinned: i == 0 }).collect()
    };
    let fake = FakeExecutor::new();
    let ctx = Launch::new(RunContext { exec: &fake, spawner: Spawner::Detached, path_dirs: &[] }, None);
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

/// The launcher socket: bound in exactly one place, the file that holds `Server`, its file
/// name only ever built by `launcher_ipc::socket_path` (never spelled out,
/// so it cannot drift between the daemon and alpheus-launch).
#[test]
fn the_launcher_socket_is_bound_only_in_socket_rs() {
    let mut binds = 0;
    for (p, t) in files::daemon_files().into_iter().filter(|(p, _)| !files::is_test_file(p)) {
        let name = files::daemon_path(&p);
        let prod = production_code(&t);
        if prod.contains("UnixListener::bind") {
            assert_eq!(name, "shell/socket/pending/conn/server.rs", "a listening socket bound in {name}");
            assert!(prod.contains("pub struct Server {"), "the file that binds the socket holds `Server`");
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
    let list = [
        "alpheus-launcher-kit/files/xbel.rs",
        "alpheus-launcher-kit/files/mounts.rs",
        "alpheus-launcher-kit/files/md5.rs",
        "alpheus-launcher/files/preview/loader.rs",
        "alpheus-launcher/state/queries/mod.rs",
    ];
    for name in list.into_iter().chain(PREVIEW_PURE.iter().copied()) {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!(", "unreachable!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for p in ["log(", "log::write", "alpheus_base::log"] {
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

/// The files read logs two fixed words and nothing else: never a path, a file name or a query.
#[test]
fn the_launcher_files_log_fixed_words() {
    let fixed = ["launcher files: unreadable", "launcher files: too large"];
    let production = production_code_without_comments(
        &["recent", "recent_plan", "stat"].map(|n| file(&format!("alpheus-launcher-kit/files/{n}.rs"))).concat(),
    );
    let logs = log_statements(&production);
    assert!(!logs.is_empty());
    for l in &logs {
        assert!(fixed.iter().any(|w| *l == format!("log(\"{w}\")")), "not a fixed word: {l}");
    }
    assert!(!production.contains("format!("), "a formatted string in the files read");
    let leak = log_statements("log(&format!(\"launcher files: {}\", path))");
    assert!(!fixed.iter().any(|w| leak[0] == format!("log(\"{w}\")")), "the check bites on a leak");
}

/// The files of one crate's `src/` that `lib.rs` reaches through its `mod` lines: the production ones
/// (a `#[cfg(test)] mod` is not followed) or, with `tests`, all of them.
fn module_files(src: &Path, tests: bool) -> Vec<PathBuf> {
    let mut found = vec![src.join("lib.rs")];
    let mut at = 0;
    while let Some(file) = found.get(at).cloned() {
        at += 1;
        let text = std::fs::read_to_string(&file).unwrap_or_else(|_| panic!("{}", file.display()));
        let code = if tests { without_comments(&text) } else { production_code_without_comments(&text) };
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let folder = file.parent().unwrap_or(src);
        let folder = if stem == "lib" || stem == "mod" { folder.to_path_buf() } else { folder.join(stem) };
        for line in code.lines() {
            let line = line.trim().rsplit("] ").next().unwrap_or("");
            let line = ["pub(crate) ", "pub(super) ", "pub "].iter().find_map(|p| line.strip_prefix(p)).unwrap_or(line);
            let Some(name) = line.strip_prefix("mod ").and_then(|m| m.strip_suffix(';')) else { continue };
            let flat = folder.join(format!("{name}.rs"));
            found.push(if flat.is_file() { flat } else { folder.join(name).join("mod.rs") });
        }
    }
    found
}

/// What in `code` could carry a text to the log and is not a fixed word: a `log(`, `note(` or
/// `log::write(` call whose argument is not one plain string literal, a print, and the log module
/// reached by another name than the three the crates use. The relay `|m| log(m)` (the notes of the
/// pure code handed to the log) is the one variable allowed: the `note(` calls it relays are read.
fn unfixed_logs(code: &str) -> Vec<String> {
    let code = code.replace("|m| log(m)", "");
    let mut out: Vec<String> =
        ["println!(", "eprintln!(", "print!(", "eprint!(", "dbg!("].iter().filter(|w| code.contains(**w)).map(|w| w.to_string()).collect();
    let known = ["use alpheus_base::log::write as log;", "alpheus_base::log::error_word(", "alpheus_base::log::kind_word("];
    if known.iter().fold(code.clone(), |c, k| c.replace(k, "")).contains("alpheus_base::log") {
        out.push("alpheus_base::log".to_string());
    }
    for call in call_texts(&code, &["log(", "note(", "log::write("]) {
        let call = call.split_whitespace().collect::<Vec<_>>().join(" ");
        let arg = call.split_once('(').map_or("", |(_, a)| a).strip_suffix(')').unwrap_or("").trim();
        let inner = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"'));
        if !inner.is_some_and(|w| !w.contains('"') && !w.contains('{')) {
            out.push(call);
        }
    }
    out
}

/// The log lines of the two launcher crates that format something, whole, each file with what its
/// lines carry and why that is no private text. Any other line of the crates is one plain literal.
const LAUNCHER_FORMATTED_LOGS: [(&str, &str, &[&str]); 5] = [
    (
        "alpheus-launcher/run/perform.rs",
        "an error's fixed word (`error_word`) and a Tools entry's index",
        &[
            "log(&format!(\"launcher history not saved ({})\", alpheus_base::log::error_word(&e)))",
            "log(&format!(\"tools: entry {i} run\"))",
        ],
    ),
    (
        "alpheus-launcher/run/typing.rs",
        "an error's fixed word (`error_word`)",
        &["log(&format!(\"launcher history not saved ({})\", alpheus_base::log::error_word(&e)))"],
    ),
    (
        "alpheus-launcher/tools/read/job_event.rs",
        "indices, counts and `Why`'s fixed words; the_tools_logs_are_fixed_words pins the placeholders",
        &[
            "note(&format!(\"tools: entry {i}: state {why}\"))",
            "note(&format!(\"tools: states read ({on} on, {off} off, {unknown} unknown)\"))",
            "note(&format!(\"tools: entry {i}: choices {why}, {k} kept\"))",
            "note(&format!(\"tools: folder cut, {n} kept\"))",
        ],
    ),
    (
        "alpheus-launcher/tools/binds/mod.rs",
        "counts only",
        &[
            "note(&format!(\"tools: binds shown ({n} binds, {groups} groups)\"))",
            "note(&format!(\"tools: binds {skipped} lines not understood\"))",
            "note(&format!(\"tools: binds cut (files {files}, bytes {bytes}, binds {binds}, groups {groups}, lines {lines}, vars {vars})\"))",
        ],
    ),
    (
        "alpheus-launcher-kit/sources/capture.rs",
        "a source's configured name, which docs/configuration.md says is logged, with fixed words and a count: never a line",
        &[
            "log(&format!(\"launcher source {:?}: {}\", source.name, refusal(&e)))",
            "log(&format!(\"launcher source {:?}: {why}, {} lines kept\", source.name, kept.len()))",
        ],
    ),
];

/// No file of the launcher's two crates logs a query, a file's name or a row: every log line of
/// every production file `lib.rs` reaches is one fixed literal, or one of the listed formatted
/// lines. The files are walked, not listed, so a new file is read from its first commit.
#[test]
fn every_file_of_the_launcher_crates_logs_fixed_words() {
    let (mut read, mut calls, mut listed) = (0, 0, Vec::new());
    for krate in ["alpheus-launcher", "alpheus-launcher-kit"] {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src");
        assert_eq!(module_files(&src, true).len(), files::files_under(&src).len(), "a file of {krate} that no `mod` line reaches");
        for file in module_files(&src, false) {
            let name = format!("{krate}/{}", file.strip_prefix(&src).expect("under src").to_string_lossy());
            let code = production_code_without_comments(&std::fs::read_to_string(&file).expect("read"));
            let entry = LAUNCHER_FORMATTED_LOGS.iter().find(|(f, _, _)| *f == name);
            let allowed = entry.map_or(&[][..], |(_, _, lines)| lines);
            let unfixed = unfixed_logs(&code);
            for line in &unfixed {
                assert!(allowed.contains(&line.as_str()), "{name}: a log line that is not fixed words: {line}");
            }
            for line in allowed {
                assert!(unfixed.iter().any(|u| u == line), "{name}: a listed line that is gone: {line}");
            }
            if let Some((f, why, _)) = entry {
                assert!(!why.is_empty() && !allowed.is_empty(), "{f}");
                listed.push(*f);
            }
            calls += call_texts(&code, &["log(", "note(", "log::write("]).len();
            read += 1;
        }
    }
    assert_eq!(listed.len(), LAUNCHER_FORMATTED_LOGS.len(), "every listed file was read: {listed:?}");
    assert!(read >= 60 && calls >= 30, "the files and their log calls were found: {read} files, {calls} calls");
    // The scanner bites on each way a text could leave, and passes a fixed word.
    assert_eq!(unfixed_logs("fn f() { log(\"launcher: symbol not typed\"); note(\"tools: binds no source\"); }"), [""; 0]);
    for leak in [
        "log::write(&format!(\"{query}\"));",
        "alpheus_base::log::write(&self.query);",
        "log(&format!(\"launcher files: {}\", file.name));",
        "note(&name);",
        "log(\"launcher: \".to_owned() + q + \"\");",
        "eprintln!(\"{query}\");",
        "use alpheus_base::log::write as tell;",
    ] {
        assert!(!unfixed_logs(leak).is_empty(), "the scanner bites on {leak}");
    }
}

/// A recent file's row runs three shapes and no other: Open (in a scope or bare), a user action with
/// the file as one whole argument, and the copies on the copy program's stdin, never on its argv.
/// (Apart from `every_launcher_activation_stays_on_the_allowlist`, which sits in a file at its ceiling.)
#[test]
fn a_file_row_stays_on_its_allowlist() {
    use alpheus_common::exec::scope::SYSTEMD_RUN;
    use alpheus_launcher::state::file_action::FileAction;
    use alpheus_launcher_kit::files::{file_kind::FileKind, recent_file::RecentFile};
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("alpheus-guardrails-files-{}-bin", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    for p in ["xdg-open", "clip-it", "print-it"] {
        std::fs::write(bin.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path_dirs = [bin.clone()];
    let scope = format!("{} ", SYSTEMD_RUN.join(" "));
    let file_path = "/home/user/Documents/my report; rm -rf ~.pdf";
    let config = "copy = [\"clip-it\"]\n[[file_actions]]\nname = \"Print\"\nrun = [\"print-it\", \"{path}\"]\n";
    let mut shapes = Vec::new();
    for spawner in [Spawner::SystemdScope, Spawner::Detached] {
        let mut l = Launcher::for_apps(LauncherConfig::from_text(config).unwrap(), vec![], History::empty(200), 1_800_000_000);
        l.set_recent(vec![RecentFile {
            path: file_path.into(),
            href: format!("file://{file_path}"),
            recency: 0,
            kind: FileKind::File,
            mime: None,
            remote: false,
            missing: false,
            facts: None,
        }]);
        for action in [FileAction::Open, FileAction::User(0), FileAction::CopyPath, FileAction::CopyName] {
            let fake = FakeExecutor::new();
            for line in ["xdg-open", "print-it", "clip-it"] {
                let argument = if line == "clip-it" { String::new() } else { format!(" {file_path}") };
                fake.ok(&format!("{scope}{line}{argument}"), "");
                fake.ok(&format!("{line}{argument}"), "");
            }
            let _ = perform(
                &mut l,
                Activation::File { index: 0, action },
                &Launch::new(RunContext { exec: &fake, spawner, path_dirs: &path_dirs }, None),
            );
            for c in fake.calls() {
                let unwrapped = c.strip_prefix(&scope).unwrap_or(&c);
                let shape = if unwrapped == format!("xdg-open {file_path}") {
                    "open"
                } else if unwrapped == format!("print-it {file_path}") {
                    "user action"
                } else if c == "clip-it" {
                    "copy"
                } else {
                    panic!("file command outside the allowlist: {c}")
                };
                shapes.push((shape, c.starts_with(&scope)));
            }
            for (_, input) in fake.inputs() {
                assert!(input == file_path.as_bytes() || input == b"my report; rm -rf ~.pdf", "only the path or the name is copied");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&bin);
    for expected in [("open", true), ("open", false), ("user action", true), ("user action", false), ("copy", false)] {
        assert!(shapes.contains(&expected), "{expected:?} never reached: {shapes:?}");
    }
}

/// Open folder runs two shapes and no other: the `gdbus` ShowItems call with the file as one
/// percent-encoded element, and on any end but a clean exit `open` of the parent folder (in a scope
/// or bare). Nothing is spawned by `perform` itself: the box closes first.
#[test]
fn open_folder_stays_on_its_allowlist() {
    use alpheus_common::exec::scope::SYSTEMD_RUN;
    use alpheus_daemon::features::launcher::show::begin;
    use alpheus_launcher::state::file_action::FileAction;
    use alpheus_launcher_kit::files::{file_kind::FileKind, recent_file::RecentFile};
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("alpheus-guardrails-folder-{}-bin", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    for p in ["xdg-open", "gdbus"] {
        std::fs::write(bin.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path_dirs = [bin.clone()];
    let scope = format!("{} ", SYSTEMD_RUN.join(" "));
    let (parent, name) = ("/home/user/Documents", "my report; rm -rf ~.pdf");
    let mut l = Launcher::for_apps(LauncherConfig::from_text("open = [\"xdg-open\"]").unwrap(), vec![], History::empty(200), 1_800_000_000);
    l.set_recent(vec![RecentFile {
        path: format!("{parent}/{name}"),
        href: String::new(),
        recency: 0,
        kind: FileKind::File,
        mime: None,
        remote: false,
        missing: false,
        facts: None,
    }]);
    let mut shapes = Vec::new();
    for spawner in [Spawner::SystemdScope, Spawner::Detached] {
        let fake = FakeExecutor::new();
        fake.watch_ok("gdbus", None);
        fake.ok(&format!("{scope}xdg-open {parent}"), "");
        fake.ok(&format!("xdg-open {parent}"), "");
        let ctx = Launch::new(RunContext { exec: &fake, spawner, path_dirs: &path_dirs }, None);
        let done = perform(&mut l, Activation::File { index: 0, action: FileAction::OpenFolder }, &ctx);
        assert!(fake.calls().is_empty(), "perform spawns nothing");
        let Ok(Done::ShowFolder(items)) = done else { panic!("{done:?}") };
        let mut run = begin(&fake, items).expect("gdbus starts");
        fake.children()[0].end(Some(1));
        assert!(run.ended(&fake));
        for c in fake.calls() {
            let unwrapped = c.strip_prefix(&scope).unwrap_or(&c);
            let shape = if unwrapped == format!("xdg-open {parent}") {
                "fallback"
            } else if c.starts_with("gdbus call --session --dest org.freedesktop.FileManager1 ") && c.ends_with("']  --timeout 2") {
                let uri = c.split('\'').nth(1).expect("the quoted URI");
                assert!(uri.starts_with("file:///") && !uri.contains([' ', ';', '"', '\'']), "one encoded element: {uri}");
                "gdbus"
            } else {
                panic!("folder command outside the allowlist: {c}")
            };
            shapes.push((shape, c.starts_with(&scope)));
        }
    }
    let _ = std::fs::remove_dir_all(&bin);
    for expected in [("gdbus", false), ("fallback", true), ("fallback", false)] {
        assert!(shapes.contains(&expected), "{expected:?} never reached: {shapes:?}");
    }
}

/// Open folder's `show.rs` may hold a watched child (an exception of
/// `the_recording_signal_reaches_only_the_recorder_alpheus_started`, the owner's go of 2026-12-16)
/// for `gdbus` only: one `spawn_watched(` call, whose program is the first element of the `gdbus`
/// argv, which `show_items` starts with the literal `"gdbus"`, and no signal of any kind.
#[test]
fn open_folder_watches_only_gdbus() {
    let code = production_code_without_comments(&file("features/launcher/show/mod.rs"))
        + &production_code_without_comments(&file("features/launcher/show/slot.rs"));
    assert_eq!(code.matches("spawn_watched(").count(), 1, "one watched child in show.rs");
    assert_eq!(code.matches("spawn_watched_free(").count(), 0);
    let begin = function_body(&code, "pub fn begin(");
    assert!(begin.contains("items.gdbus.split_first()"), "the program is the gdbus argv's first element: {begin}");
    assert!(begin.contains("exec.spawn_watched(prog, "), "{begin}");
    let pure = production_code_without_comments(&file("alpheus-launcher/files/show.rs"));
    let items = function_body(&pure, "pub fn show_items(");
    let argv = items.split_once("let gdbus = [").expect("the gdbus argv").1.trim_start();
    assert!(argv.starts_with("\"gdbus\","), "the argv starts with gdbus: {argv}");
    for signal in [".interrupt()", ".terminate()", "kill(", "SIGTERM", "SIGKILL"] {
        assert!(!code.contains(signal), "{signal} in show.rs");
    }
}

/// The launcher's guard logs the place only (as the pad's): a panic message can quote the query, a
/// menu line or a password, which are never logged. The guard's body is read in both views, and the
/// whole-file lists keep their comments, so a leak form appears in neither.
#[test]
fn the_launcher_guard_never_logs_a_panic_payload() {
    const LEAKS: [&str; 4] = ["panic_text", "downcast", "Err(p)", "Err(payload)"];
    let host = &file("shell/guard.rs");
    assert!(
        function_body(&production_code_without_comments(host), "fn guarded_with<R>(").contains("Err(_) =>"),
        "the payload is not even bound"
    );
    for guard in both_bodies(host, "fn guarded_with<R>(") {
        for leak in LEAKS {
            assert!(!guard.contains(leak), "the launcher's guard must never read the panic's message ({leak}): {guard}");
        }
    }
    assert!(!production_code(host).contains("panic_text"), "shell/guard.rs formats no panic payload");
    // The scan threads read .desktop files and source lines: a payload there can quote them.
    let scan = production_code(
        &["apps", "catalog", "commands", "scan_env", "source_plan", "spawn"]
            .map(|n| file(&format!("alpheus-launcher-kit/scan/{n}.rs")))
            .concat(),
    );
    for leak in LEAKS.iter().chain(["|p|"].iter()) {
        assert!(!scan.contains(leak), "features/launcher/scan.rs must never read a panic's message ({leak})");
    }
}

/// The query history is typed text: its file is written by `queries/mod.rs` alone (through `state_file`),
/// no other file spells its name or writes the disk for it, and the file's path is only built by
/// `queries::path_for`, which is `None` with the key at 0.
#[test]
fn the_query_history_is_written_only_by_queries_rs() {
    let mut users = Vec::new();
    for (p, t) in
        files::daemon_files().into_iter().filter(|(p, _)| !files::is_test_file(p) && p.file_name().is_some_and(|n| n != "files_tests.rs"))
    {
        let name = files::daemon_path(&p);
        let prod = production_code(&t);
        if name != "alpheus-launcher/state/queries/mod.rs" {
            assert!(!prod.contains("launcher-queries") && !prod.contains("queries::FILE_NAME"), "the file's name in {name}");
            if prod.contains("Queries") {
                for w in ["write_private(", "fs::write(", "File::create(", "OpenOptions", "rename("] {
                    assert!(!prod.contains(w), "{w} in {name}, which holds the query history");
                }
                users.push(name);
            }
        }
    }
    users.sort();
    assert_eq!(users, ["alpheus-launcher/run/perform.rs", "features/launcher/surface/outcome.rs"], "who touches the query history");
    let q = production_code_without_comments(&file("alpheus-launcher/state/queries/mod.rs"));
    assert_eq!(q.matches("write_private(").count(), 1, "one write, through state_file");
    // Both loads go through `read`, the one place the file is opened.
    for f in ["pub fn load(", "pub fn load_for_update("] {
        assert!(function_body(&q, f).contains("Self::read("), "{f} reads through `read`");
    }
    assert_eq!(q.matches("read_private(").count(), 1, "one read, through state_file");
    let (load, save) = (function_body(&q, "fn read("), function_body(&q, "pub fn save("));
    assert!(
        load.find("limit > 0").is_some_and(|a| a < load.find("read_private(").unwrap_or(0)),
        "load asks the key before it reads: {load}"
    );
    assert!(save.trim_start_matches('{').trim_start().starts_with("if self.limit == 0 {"), "save asks the key first: {save}");
    assert!(function_body(&q, "pub fn path_for(").contains("(limit > 0)"), "no path with the key off");
    // `record` is a no-op with the key off, and the host builds the path only through `path_for`.
    assert!(function_body(&q, "pub fn record(").contains("self.limit == 0"));
    assert!(production_code(&file("features/launcher/host/mod.rs")).contains("queries::path_for("));
}

/// A query is never in a log line: the history logs one fixed word, and nothing formatted.
#[test]
fn the_query_history_logs_a_fixed_word() {
    for name in ["alpheus-launcher/run/perform.rs", "features/launcher/surface/outcome.rs"] {
        let code = production_code_without_comments(&file(name));
        for l in log_statements(&code).into_iter().filter(|l| l.contains("queries")) {
            assert_eq!(l, "log(\"launcher queries: unwritable\")", "{name}");
        }
    }
    let q = production_code(&file("alpheus-launcher/state/queries/mod.rs"));
    assert!(!q.contains("log(") && !q.contains("alpheus_base::log"), "queries.rs logs nothing");
    // Nothing in the record and forget paths formats, prints or logs anything but the fixed word:
    // the query is a local there, and a `{}` or `{q}` would carry it out.
    let run = production_code_without_comments(&file("alpheus-launcher/run/perform.rs"));
    let outcome = production_code_without_comments(&file("features/launcher/surface/outcome.rs"));
    let paths = [
        ("queries.rs", q.clone()),
        ("run.rs record_query", function_body(&run, "fn record_query(").to_string()),
        ("outcome.rs recall", function_body(&outcome, "fn recall(").to_string()),
        ("outcome.rs forget_query", function_body(&outcome, "fn forget_query(").to_string()),
    ];
    for (what, body) in paths {
        for w in [
            "format!(",
            "format_args!(",
            "println!(",
            "eprintln!(",
            "print!(",
            "eprint!(",
            "dbg!(",
            "write!(",
            "writeln!(",
            "panic!(",
            "{}",
            "{:?}",
            "{q}",
        ] {
            assert!(!body.contains(w), "{w} in {what}: a query would reach a log or a message");
        }
    }
}

/// Quick notes: a press on the bar while the pad is open closes
/// it, and the launcher button then opens the launcher — opening one closes the other. Only the
/// launcher's own close swallows its button (`click`'s `launcher_was_open`).
#[test]
fn a_bar_press_swallows_only_a_launcher_it_closed() {
    let prod = production_code_without_comments(&file("wayland/input/pointer.rs"));
    let body = function_body(&prod, "fn bar_press(");
    assert!(body.contains("app.click(qh, i, ev.position.0, b, launcher_was_open)"), "click gets the launcher's own state: {body}");
    assert!(!body.contains("launcher_was_open || notes_was_open"), "the pad's close never swallows the launcher button");
}

/// Quick Look's content follows the selection on every path that redraws the box (a key, a click, the
/// catalog's, the files' or the windows' mail re-filtering the rows), so the sync sits in the draw,
/// before the rows are rendered, and not in the key's outcome alone.
#[test]
fn the_draw_syncs_the_preview_before_it_renders() {
    let prod = production_code_without_comments(&file("features/launcher/surface/draw.rs"));
    let body = function_body(&prod, "fn launcher_redraw(");
    let sync = body.find("preview_sync(").expect("launcher_redraw syncs the preview");
    let draw = body.find("open.draw(").expect("launcher_redraw draws the box");
    assert!(sync < draw, "the preview is loaded before the rows are rendered: {body}");
    assert!(function_body(&prod, "fn draw(").contains("render_with("), "the box's draw renders the rows");
}

/// A thumbnail is blitted over the painted rows, and the rows do not carry its pixels: the draw is
/// skipped as "the frame on screen" only when the rows AND the shown thumbnail (its file and request)
/// are unchanged, and the committed thumbnail is remembered for the next comparison.
#[test]
fn the_draw_is_skipped_only_when_the_rows_and_the_thumbnail_are_unchanged() {
    let prod = production_code_without_comments(&file("features/launcher/surface/draw.rs"));
    let body = function_body(&prod, "fn draw(");
    let skip = body.find("self.is_on_screen(&rows, thumbnail)").expect("the box's draw skips an unchanged frame");
    assert!(body[..skip].contains("let thumbnail = self.model.thumbnail_id()"), "{body}");
    assert!(body[skip..].contains("self.last = Some((rows, thumbnail"), "a commit remembers its thumbnail: {body}");
    let check = function_body(&prod, "fn is_on_screen(");
    assert!(check.contains("== thumbnail"), "the thumbnail must match too: {check}");
    assert!(check.contains("r == rows"), "and the rows: {check}");
}

/// Quick Look's loader is the one thread of the launcher's files: spawned only in `preview.rs`, only
/// after the running flag was taken, and nothing else in the launcher's folder starts a thread.
#[test]
fn the_preview_loader_starts_only_behind_its_running_flag() {
    let prod = production_code_without_comments(&file("alpheus-launcher/files/preview/loader.rs"));
    let body = function_body(&prod, "fn spawn_with(");
    let flag = body.find("LOADER_RUNNING.swap(true").expect("the flag is taken first");
    let spawn = body.find("thread::Builder").expect("the loader is spawned here");
    assert!(flag < spawn, "the flag comes before the spawn: {body}");
    assert!(body[..flag].contains("return") || body[flag..spawn].contains("return Started::Busy"), "a taken flag spawns nothing: {body}");
    assert_eq!(prod.matches("thread::Builder").count(), 1);
    assert_eq!(prod.matches("spawn_with(").count(), 2, "its definition and spawn_loader's one call");
    for (p, text) in files::daemon_files() {
        let name = files::daemon_path(&p);
        if !files::is_of(&name, "features/launcher") {
            continue;
        }
        if name == "alpheus-launcher/files/preview/loader.rs" || files::is_test_file(&p) {
            continue;
        }
        let code = production_code(&text);
        for token in ["LOADER_RUNNING", "alpheus-preview"] {
            assert!(!code.contains(token), "{} names the loader's {token}", p.display());
        }
        if name.starts_with("alpheus-launcher/files/") || name.starts_with("alpheus-launcher-kit/files/") {
            assert!(!code.contains("thread::"), "{} starts a thread beside the loader", p.display());
        }
    }
}
