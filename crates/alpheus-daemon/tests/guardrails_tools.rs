//! The Tools menu's guardrails: what every built-in spawns is the configured command, a tab, or one
//! of the pinned diagnostics lines; its pure parts have no panicking path and log nothing; its log
//! lines are fixed words. Separate from `guardrails.rs`, which sits at its ceiling.

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{assert_placeholders_reached, function_body, panicking_index, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, listed};

/// The production files of `src/` (and of `alpheus-base`, named `alpheus-base/<path>`), without the `tests.rs` files.
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files::daemon_files();
    f.into_iter().filter(|(p, _)| !files::is_test_file(p)).collect()
}

/// Path of `p` relative to `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) (e.g. `features/tools/app/mod.rs`).
fn relative_path(p: &Path) -> String {
    files::daemon_path(p)
}

/// Removes a directory when it goes out of scope, even through a panic.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every built-in's argv is the configured command, `[actions] open_tab` with the tab, or the
/// terminal running `alpheus --tab <tab>`, nothing else, never through a shell. The diagnostics are
/// the only ones that name a program of their own, each in the one form pinned below: the fixed USB
/// events script and the default USB reset (the only two `sh -c`, both in the held terminal), the
/// control center with `--preset` (bare: it opens its own surface), and the ten nmap lines, each target behind `--`.
#[test]
fn every_builtin_argv_stays_on_the_allowlist() {
    use alpheus_config::panels::quick_config::QuickConfig;
    use alpheus_daemon::features::tools::Commands;
    use alpheus_launcher::tools::catalog::builtin::Builtin;
    /// The built-in's command as words: what the list below compares.
    fn builtin_argv(b: &Builtin, c: &Commands) -> Result<Option<Vec<String>>, String> {
        Ok(alpheus_daemon::features::tools::builtin_argv(b, c)?.map(|a| a.as_slice().to_vec()))
    }

    use alpheus_config::tools::builtin_commands::BuiltinCommands;

    use alpheus_launcher::tools::catalog::builtin::builtin_action::BuiltinAction;
    use alpheus_launcher::tools::catalog::builtin::table::BUILTINS;
    use alpheus_launcher::tools::diag::subnet::Subnet;
    struct Net;
    impl Subnet for Net {
        fn default_v4(&self) -> Option<String> {
            Some("192.168.1.0/24".to_string())
        }
    }
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("alpheus-guardrails-{}-builtins", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    let _bin_guard = RemoveOnDrop(bin.clone());
    let programs = ["alpheus-lock", "keepawake", "nightlight", "my-ctl", "foot", "alpheus"];
    for p in programs {
        std::fs::write(bin.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let dirs = [bin];
    let mut quick = QuickConfig::default();
    quick.keep_awake.toggle = Some(alpheus_common::exec::argv::Argv::fixed(&["keepawake", "--flip"]));
    quick.night_light.toggle = Some(alpheus_common::exec::argv::Argv::fixed(&["nightlight"]));
    let reload = vec!["my-ctl".to_string(), "reload-bar".to_string()];
    let reload_command = alpheus_common::exec::argv::Argv::new(reload.clone()).unwrap();
    // A set `open_tab` is run as given (empty, a tab asks the managed window and spawns nothing).
    let open_tab = alpheus_common::exec::argv::Argv::fixed(&["alpheus", "--tab", "{tab}"]);
    let hold = alpheus_common::exec::argv::Argv::fixed(&["foot", "--hold", "-e"]);
    let usb_reset = BuiltinCommands::default().usb_reset;
    let c = Commands {
        quick: &quick,
        reload: Some(&reload_command),
        open_tab: Some(&open_tab),
        terminal_hold: &hold,
        usb_reset: usb_reset.as_ref(),
        subnet: &Net,
        choice: None,
        text: None,
        path_dirs: &dirs,
    };
    let strings = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    // The nmap lines, one per scan label; the `choice` and `text` are the box's answers.
    let held = |rest: &[&str]| strings(&["foot", "--hold", "-e"]).into_iter().chain(strings(rest)).collect::<Vec<String>>();
    let scans: [(&str, Option<&str>, Vec<String>); 10] = [
        ("Host discovery (ping sweep)", None, held(&["nmap", "-sn", "192.168.1.0/24"])),
        ("Quick scan (common ports)", Some("t"), held(&["nmap", "-F", "--", "t"])),
        ("Full scan (all ports)", Some("t"), held(&["nmap", "-p-", "--", "t"])),
        ("Services and versions", Some("t"), held(&["nmap", "-sV", "--", "t"])),
        ("Default scripts and versions", Some("t"), held(&["nmap", "-sC", "-sV", "--", "t"])),
        ("Specific ports", Some("t 22,80"), held(&["nmap", "-p", "22,80", "--", "t"])),
        ("UDP scan (top 20, sudo)", Some("t"), held(&["sudo", "nmap", "-sU", "--top-ports", "20", "--", "t"])),
        ("Vulnerabilities (--script vuln)", Some("t"), held(&["nmap", "--script", "vuln", "--", "t"])),
        ("OS detection (sudo)", Some("t"), held(&["sudo", "nmap", "-O", "--", "t"])),
        ("Aggressive scan -A (sudo)", Some("t"), held(&["sudo", "nmap", "-A", "--", "t"])),
    ];
    let scan = BUILTINS.iter().find(|b| b.id == "diag.scan").expect("the scan built-in");
    for (label, text, expected) in scans {
        let c = Commands { choice: Some(label), text, ..c };
        assert_eq!(builtin_argv(scan, &c), Ok(Some(expected)), "{label}");
    }
    let mut spawned = 0;
    for b in &BUILTINS {
        if b.action == BuiltinAction::Scan {
            continue;
        }
        let got = builtin_argv(b, &c).unwrap_or_else(|e| panic!("{}: {e}", b.id));
        let expected: Option<Vec<String>> = match b.action {
            BuiltinAction::Lock => quick.lock.as_ref().map(|c| c.as_slice().to_vec()),
            BuiltinAction::Toggle(t) => t.config(&quick).toggle.as_ref().map(|c| c.as_slice().to_vec()),
            BuiltinAction::Reload => Some(reload.clone()),
            BuiltinAction::Tab => {
                let slug = b.id.strip_prefix("tab.").expect("a tab id");
                Some(["alpheus", "--tab", slug].map(String::from).to_vec())
            }
            BuiltinAction::UsbEvents => Some(held(&[
                "sh",
                "-c",
                "trap 'trap - EXIT INT TERM; kill 0' EXIT INT TERM; udevadm monitor --udev --subsystem-match=usb & journalctl -kf -n 30 --grep=usb",
            ])),
            BuiltinAction::UsbReset => Some(held(&["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"])),
            // The one program of its own besides the diagnostics: the QR card beside the daemon, no argument.
            BuiltinAction::WifiQr => {
                Some(vec![std::env::current_exe().unwrap().with_file_name("alpheus-wifi-qr").to_string_lossy().into_owned()])
            }
            _ => None,
        };
        assert_eq!(got, expected, "{}", b.id);
        if let Some(argv) = got {
            // The two pinned scripts above are the only shell lines.
            let shell = matches!(b.action, BuiltinAction::UsbEvents | BuiltinAction::UsbReset);
            assert!(shell || !argv.iter().any(|a| a == "sh" || a == "-c"), "{}: {argv:?}", b.id);
            spawned += 1;
        }
    }
    assert!(spawned >= 5, "the spawning built-ins were reached: {spawned}");
}

/// The Tools menu's pure parts: no panicking path (a name, a command or a choice
/// may sit in a message), no log (their notes go through a callback the glue logs), no slicing by
/// range. Production code only.
const TOOLS_PURE: [&str; 73] = [
    "features/tools/mod.rs",
    "alpheus-launcher/tools/mod.rs",
    "features/tools/app/binds_disk.rs",
    "features/tools/app/commands.rs",
    "features/tools/app/context.rs",
    "features/tools/app/scheduler.rs",
    "alpheus-config/tools/mod.rs",
    "alpheus-config/tools/builtin_commands.rs",
    "alpheus-config/tools/category_config.rs",
    "alpheus-config/tools/entry_config.rs",
    "alpheus-config/tools/limits.rs",
    "alpheus-config/tools/tools_config.rs",
    "alpheus-config/tools/validate.rs",
    "alpheus-launcher/tools/catalog/mod.rs",
    "alpheus-launcher/tools/catalog/availability.rs",
    "alpheus-launcher/tools/catalog/blocked.rs",
    "alpheus-launcher/tools/catalog/category.rs",
    "alpheus-launcher/tools/catalog/choices.rs",
    "alpheus-launcher/tools/catalog/clip.rs",
    "alpheus-launcher/tools/catalog/context.rs",
    "alpheus-launcher/tools/catalog/entry.rs",
    "alpheus-launcher/tools/catalog/entry_kind.rs",
    "alpheus-launcher/tools/catalog/flat.rs",
    "alpheus-launcher/tools/catalog/item.rs",
    "alpheus-launcher/tools/catalog/program.rs",
    "alpheus-launcher/tools/catalog/builtin/mod.rs",
    "alpheus-launcher/tools/catalog/builtin/builtin_action.rs",
    "alpheus-launcher/tools/catalog/builtin/states.rs",
    "alpheus-launcher/tools/catalog/builtin/table.rs",
    "alpheus-launcher/tools/nav/mod.rs",
    "alpheus-launcher/tools/nav/counts.rs",
    "alpheus-launcher/tools/nav/job.rs",
    "alpheus-launcher/tools/nav/level.rs",
    "alpheus-launcher/tools/nav/row_id.rs",
    "alpheus-launcher/tools/nav/state/mod.rs",
    "alpheus-launcher/tools/nav/state/chips.rs",
    "alpheus-launcher/tools/nav/state/keybindings.rs",
    "alpheus-launcher/tools/nav/state/panel_state.rs",
    "alpheus-launcher/tools/nav/state/rows.rs",
    "alpheus-launcher/tools/nav/state_job.rs",
    "alpheus-launcher/tools/nav/step.rs",
    "alpheus-launcher/tools/nav/steps.rs",
    "alpheus-launcher/tools/nav/tool_action.rs",
    "alpheus-launcher/tools/nav/tool_row.rs",
    "alpheus-launcher/tools/nav/trail.rs",
    "alpheus-launcher/tools/panel/mod.rs",
    "alpheus-launcher/tools/panel/action.rs",
    "alpheus-launcher/tools/panel/label.rs",
    "alpheus-launcher/tools/panel/line.rs",
    "alpheus-launcher/tools/panel/page.rs",
    "alpheus-launcher/tools/panel/panel_row.rs",
    "alpheus-launcher/tools/panel/recent.rs",
    "alpheus-launcher/tools/panel/slot.rs",
    "alpheus-launcher/tools/panel/tab.rs",
    "alpheus-launcher/tools/diag/mod.rs",
    "alpheus-launcher/tools/diag/argv.rs",
    "alpheus-launcher/tools/diag/proc_subnet.rs",
    "alpheus-launcher/tools/diag/scan.rs",
    "alpheus-launcher/tools/diag/subnet.rs",
    "alpheus-launcher/tools/read/mod.rs",
    "alpheus-launcher/tools/read/why.rs",
    "alpheus-launcher/tools/binds/mod.rs",
    "alpheus-launcher/tools/binds/bind.rs",
    "alpheus-launcher/tools/binds/cut.rs",
    "alpheus-launcher/tools/binds/dialect.rs",
    "alpheus-launcher/tools/binds/files.rs",
    "alpheus-launcher/tools/binds/limits.rs",
    "alpheus-launcher/tools/binds/load.rs",
    "alpheus-launcher/tools/binds/parse.rs",
    "alpheus-launcher/tools/binds/roots.rs",
    "alpheus-launcher/tools/binds/mango.rs",
    "alpheus-launcher/tools/binds/sway.rs",
    "alpheus-launcher/tools/binds/describe.rs",
];

#[test]
fn the_tools_pure_parts_have_no_panicking_path_and_log_nothing() {
    let logs = "it logs fixed words, the_tools_logs_are_fixed_words reads it";
    let join = "glue on App (clock, launcher calls); the_tools_logs_are_fixed_words reads it";
    assert_listed(
        &TOOLS_PURE,
        "features/tools",
        &[
            ("alpheus-launcher/tools/read/job_event.rs", logs),
            ("alpheus-launcher/tools/read/spawn.rs", logs),
            ("features/tools/app/mod.rs", logs),
            ("features/tools/join.rs", join),
        ],
    );
    let files = source_files();
    for name in TOOLS_PURE.iter().copied() {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in [".expect(", ".unwrap()", "panic!(", "log(", "log::write", "alpheus_base::log"] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for code in production_code_without_comments(t).lines() {
            if let Some(why) = panicking_index(code) {
                panic!("{why} in {name}'s production code");
            }
        }
    }
}

// ---- The Tools menu's glue. ----

/// The placeholders a Tools log line may interpolate: positions, counts, a built-in's static id and
/// a `Why`'s fixed words. Never a name, a command, a choice, a line or the query.
const TOOLS_LOG_PLACEHOLDERS: [&str; 8] = ["{i}", "{n}", "{k}", "{on}", "{off}", "{unknown}", "{id}", "{why}"];

/// The first `log(` or `note(` call in `code` that is not fixed words, if any. The relay
/// `|m| log(m)` (the notes of the pure code handed to the log) is the one variable allowed.
fn tools_unfixed_log(code: &str) -> Option<String> {
    let code = code.replace("|m| log(m)", "");
    for opener in ["log(", "note("] {
        let mut rest = code.as_str();
        while let Some(i) = rest.find(opener) {
            let before = rest[..i].chars().next_back();
            let call = &rest[i..];
            // A longer name (`catalog(`, `tools_note(`) is not the call.
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                rest = &call[opener.len()..];
                continue;
            }
            let mut depth = 0usize;
            let mut end = call.len();
            for (j, c) in call.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = j + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let mut text = call[..end].to_string();
            for ok in TOOLS_LOG_PLACEHOLDERS {
                text = text.replace(ok, "");
            }
            let arg = call[opener.len()..end.saturating_sub(1)].trim();
            let arg = arg.strip_prefix("&format!(").and_then(|a| a.strip_suffix(')')).unwrap_or(arg).trim();
            let literal = arg.starts_with('"') && arg.ends_with('"') && arg.len() >= 2;
            if !literal || text.contains('{') || text.contains("+ ") {
                return Some(call[..end].to_string());
            }
            rest = &call[end..];
        }
    }
    None
}

#[test]
fn the_tools_logs_are_fixed_words() {
    let files = source_files();
    let (mut seen, mut all) = (0, String::new());
    for name in listed(
        "features/tools",
        &TOOLS_PURE.map(|f| (f, "a pure file: it logs nothing, TOOLS_PURE reads it")),
        [
            "alpheus-launcher/tools/read/job_event.rs",
            "alpheus-launcher/tools/read/spawn.rs",
            "features/tools/app/mod.rs",
            "features/tools/join.rs",
        ],
    ) {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        // The code alone: a commented example of a line that would leak is not read as a log call,
        // and a trailing comment is not part of the call the helper reads.
        let code = production_code_without_comments(t);
        assert_eq!(tools_unfixed_log(&code), None, "a log call in {name} names more than fixed words");
        seen += code.matches("log(").count() + code.matches("note(").count();
        all += &code;
    }
    assert_placeholders_reached(&TOOLS_LOG_PLACEHOLDERS, &all, &["log(", "note("]);
    let run = &files.iter().find(|(p, _)| relative_path(p) == "alpheus-launcher/run/perform.rs").expect("run.rs").1;
    // `perform_tool`'s body in the code view: a comment can neither end it early nor pass for a log
    // call.
    let mut found = false;
    {
        let perform_tool = function_body(&production_code_without_comments(run), "fn perform_tool").to_string();
        assert_eq!(tools_unfixed_log(&perform_tool), None, "a log call in perform_tool names more than fixed words");
        found |= perform_tool.contains("log(");
    }
    assert!(seen >= 8 && found, "the log calls were found: {seen}");
}

/// The Keybindings level's log lines: the pure `binds::notes` words them in fixed words and counts
/// (never a path, combo, command or group name), and the glue hands them to the log through the
/// one relay `|m| log(m)`, nothing else of a load.
#[test]
fn binds_logs_are_fixed_words_and_counts() {
    let files = source_files();
    let text = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    let pure = text("alpheus-launcher/tools/binds/mod.rs");
    let mut notes = function_body(&pure, "pub fn notes(").to_string();
    for line in ["tools: binds no source", "tools: binds shown (", "lines not understood", "tools: binds cut ("] {
        assert!(notes.contains(line), "binds::notes says {line:?}");
    }
    assert!(notes.matches("note(").count() >= 4, "the four lines are note calls");
    // The counts, each a number of the load: nothing else may be formatted into a line.
    for count in ["{n}", "{groups}", "{skipped}", "{files}", "{bytes}", "{binds}", "{lines}", "{vars}"] {
        notes = notes.replace(count, "");
    }
    assert_eq!(tools_unfixed_log(&notes), None, "a binds note names more than fixed words and counts");
    let glue = text("features/tools/app/mod.rs");
    let open = function_body(&glue, "fn tools_open_binds(");
    assert!(open.contains("binds::notes(&b, &mut |m| log(m))"), "the glue logs a load through binds::notes");
    assert_eq!(open.matches("log(").count(), 1, "and nothing else");
}

#[test]
fn the_tools_log_guardrail_helper_bites() {
    assert_eq!(tools_unfixed_log("log(\"tools: read failed\");"), None);
    assert_eq!(tools_unfixed_log("log(&format!(\"tools: built-in {id}\"));"), None);
    assert_eq!(tools_unfixed_log("note(&format!(\"tools: entry {i}: choices {why}, {k} kept\"));"), None);
    assert_eq!(tools_unfixed_log("let c = tools_catalog(&config); Catalog::build(a, b, &mut |m| log(m));"), None);
    assert!(tools_unfixed_log("log(&format!(\"tools: entry {name}\"));").is_some(), "a name");
    assert!(tools_unfixed_log("log(&format!(\"tools: entry {}\", e.name));").is_some(), "a bare placeholder");
    assert!(tools_unfixed_log("log(&text);").is_some(), "a variable");
    assert!(tools_unfixed_log("note(&line);").is_some(), "a variable note");
    assert!(tools_unfixed_log("log(\"a\"); log(&format!(\"{choice}\"));").is_some());
}

/// The keybinding cheatsheet's parser (`alpheus-launcher/tools/binds/`) is pure: it reads only through
/// its `Files` seam (the glue fills it), never writes, runs, spawns or logs, and has no panicking
/// path (a config line, a path or a command may sit in a message). Production code only; every
/// file of the folder, present and future.
#[test]
fn the_binds_folder_is_pure() {
    let mut seen = 0;
    for (p, t) in source_files() {
        let name = relative_path(&p);
        if !name.starts_with("alpheus-launcher/tools/binds/") {
            continue;
        }
        seen += 1;
        let production = production_code(&t);
        for word in [
            "File::create",
            "OpenOptions",
            "std::fs::",
            "use std::fs",
            "fs::read",
            "UnixStream",
            "Command",
            "thread::",
            "log(",
            "log::write",
            "alpheus_base::log",
            ".expect(",
            ".unwrap()",
            "panic!(",
            "unreachable!(",
            "todo!(",
            "unimplemented!(",
        ] {
            assert!(!production.contains(word), "{word} in {name}'s production code");
        }
        for code in production_code_without_comments(&t).lines() {
            if let Some(why) = panicking_index(code) {
                panic!("{why} in {name}'s production code");
            }
        }
    }
    assert!(seen >= 3, "the binds folder was not found");
}
