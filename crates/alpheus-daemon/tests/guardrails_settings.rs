//! The settings feature's guardrails, read from the daemon's sources: its log lines carry a key
//! name or a count and nothing else, and the settings file reaches the disk through `state_file`
//! only. Separate from `guardrails.rs`, which sits at its ceiling; the scanners are the same
//! (`support/code.rs`). The files are read from the folder, so a new one is pinned the day it exists.

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{call_texts, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// Every production file of the settings: the glue in `features/settings/`, named by its path under
/// `src/`, and the pure half in `alpheus-settings`, named `alpheus-settings/settings/<path>` (the `tests.rs` gone).
fn settings_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let moved = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-settings/src");
    let named = |root: &Path, folder: &str, prefix: &str| -> Vec<(String, String)> {
        files_under(&root.join(folder))
            .into_iter()
            .filter(|(p, _)| !files::is_test_file(p))
            .map(|(p, t)| (format!("{prefix}{}", p.strip_prefix(root).unwrap().display()), production_code_without_comments(&t)))
            .collect()
    };
    let (glue, pure) = (named(&src, "features/settings", ""), named(&moved, "settings", "alpheus-settings/"));
    assert!(glue.len() >= 8 && pure.len() >= 6, "the settings files were found: {} {}", glue.len(), pure.len());
    glue.into_iter().chain(pure).collect()
}

/// The lines the feature may say, as the call is written: a table key's name and counts, never a value or a name of the file's own.
const SAYS: &[&str] = &[
    "say(\"settings: file not ours\")",
    "say(\"settings: file too large\")",
    "say(\"settings: file not read\")",
    "say(&format!(\"settings: {} unknown keys ignored\", unknown.len()))",
    "say(&format!(\"settings: a saved setting was not applied: {}\", s.key))",
    "say(&format!(\"settings: {n} saved settings in use\"))",
];

#[test]
fn settings_logs_are_fixed_words_a_key_name_or_a_count() {
    let mut seen = 0;
    for (name, code) in settings_files() {
        assert!(!code.contains("log::write(") || name == "features/settings/mod.rs", "{name} logs outside `say`");
        for call in call_texts(&code, &["say(", "log("]) {
            seen += 1;
            assert!(SAYS.contains(&call.as_str()), "a settings log that is not listed in {name}: {call}");
        }
    }
    assert!(seen >= SAYS.len(), "the settings log calls were found: {seen}");
}

/// The file's name is held in `file.rs` only, and it reaches the disk through `state_file`: no
/// other file of the feature opens, writes or removes anything.
#[test]
fn the_settings_file_is_written_only_through_state_file() {
    for (name, code) in settings_files() {
        let direct = ["fs::write(", "fs::remove_file(", "File::create(", "OpenOptions", "fs::rename(", "fs::read("];
        assert!(!direct.iter().any(|d| code.contains(d)), "{name} touches the disk itself");
        if name != "alpheus-settings/settings/file.rs" {
            assert!(!code.contains("settings.toml"), "the file's name in {name}");
            assert!(!code.contains("write_private(") && !code.contains("read_private("), "{name} reaches the file without file.rs");
        }
    }
    let file = settings_files().into_iter().find(|(n, _)| n == "alpheus-settings/settings/file.rs").expect("file.rs").1;
    assert!(file.contains("write_private(") && file.contains("read_private(") && file.contains("remove_private("));
}

/// Only the table's keys are read from the file: a value is never looked up by a name of the file's
/// own, so a hand-edited key reaches no command, hook or binding.
#[test]
fn the_file_is_read_through_the_table_of_keys() {
    let file = settings_files().into_iter().find(|(n, _)| n == "alpheus-settings/settings/file.rs").expect("file.rs").1;
    assert!(file.contains("for key in KEYS {"), "parse walks the table");
    assert!(!file.contains("toml::from_str::<BarConfig>") && !file.contains("BarConfig::from_text"), "the file is not read as a bar.toml");
}

/// The one line of the verbs: a failed write's kind. Every `log::write(` of the feature is in this
/// list, so a value, a path or a key's content cannot be added to a line without this test seeing it.
const LOGS: &[&str] = &[
    "log::write(&format!(\"settings: not saved ({kind:?})\"))",
    // The bar's fonts rebuilt in place (apply/bar/mod.rs): fixed words, the family is never named.
    "log::write(\"settings: font replaced\")",
    "log::write(\"settings: fonts not rebuilt\")",
    "log::write(\"settings: clock period kept\")",
];

#[test]
fn no_log_line_in_settings_formats_a_value() {
    let mut seen = 0;
    for (name, code) in settings_files() {
        for call in call_texts(&code, &["log::write("]) {
            seen += 1;
            assert!(LOGS.contains(&call.as_str()), "a settings log that is not listed in {name}: {call}");
        }
        assert!(!code.contains("println!") && !code.contains("eprintln!") && !code.contains("dbg!"), "{name} prints");
    }
    assert_eq!(seen, LOGS.len(), "the listed log calls were found");
}

/// The restart's two lines, in `startup/run/stop.rs`: a fixed word, and the kind of the error that kept
/// the daemon from starting again, never the program's path or its arguments.
const RESTART_LOGS: &[&str] = &[
    "log(\"settings: restarting\")",
    "log(\"settings: restart failed (InvalidInput)\")",
    "log(&format!(\"settings: restart failed ({:?})\", io::Error::last_os_error().kind()))",
];

#[test]
fn the_restart_says_fixed_words_and_an_error_kind() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/startup/run/stop.rs")).unwrap();
    let code = production_code_without_comments(&text);
    let said: Vec<String> = call_texts(&code, &["log("]).into_iter().filter(|c| c.contains("settings:")).collect();
    assert_eq!(said.len(), RESTART_LOGS.len(), "{said:?}");
    for call in &said {
        assert!(RESTART_LOGS.contains(&call.as_str()), "a restart log that is not listed: {call}");
    }
    assert!(code.contains("execv(c\"/proc/self/exe\""), "the daemon starts again from its own image");
}

/// Every production file of the daemon with its path under `src/` (the `tests.rs` gone).
fn daemon_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // The notify family's models moved to `alpheus-notify`: read there too, named `alpheus-notify/<path>`.
    let notify = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-notify/src");
    let named = |root: &Path, prefix: &str| -> Vec<(String, String)> {
        files_under(root)
            .into_iter()
            .filter(|(p, _)| !files::is_test_file(p))
            .map(|(p, t)| (format!("{prefix}{}", p.strip_prefix(root).unwrap().display()), production_code_without_comments(&t)))
            .collect()
    };
    let mut files = named(&src, "");
    files.extend(named(&notify, "alpheus-notify/"));
    // The settings' pure half, the launcher keys' reader with it, is `alpheus-settings`.
    files.extend(named(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-settings/src"), "alpheus-settings/"));
    // `read_config`, the one launcher read the features call, went down to `alpheus-config` with the launcher's keys.
    let launcher = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-config/src/launcher");
    files.extend(named(&launcher, "alpheus-config/launcher/"));
    assert!(
        files.iter().any(|(name, code)| name == "alpheus-config/launcher/launcher_config.rs" && code.contains("pub fn read_config(")),
        "read_config"
    );
    files
}

/// A launcher read that skips the saved values ignores what the user set in the control center on
/// that path: launcher.toml is loaded through `load_over` (or `read_config`, which passes the held
/// values), and the plain `load` stays in the three files that own the reading or say what the
/// file alone holds.
#[test]
fn launcher_config_is_loaded_only_through_the_overlay() {
    let owners = ["alpheus-settings/settings/launcher.rs"];
    let (mut over, mut reads) = (0, 0);
    for (name, code) in daemon_files() {
        if !owners.contains(&name.as_str()) {
            assert!(!code.contains("LauncherConfig::load("), "{name} loads launcher.toml without the saved values");
        }
        over += code.matches("LauncherConfig::load_over(").count();
        for call in call_texts(&code, &["read_config("]) {
            reads += 1;
            assert!(
                call.contains("saved.launcher") || call.contains("saved: &toml::Table") || call.contains("&saved,"),
                "{name}: a launcher read without the held values: {call}"
            );
        }
    }
    assert!(over >= 5 && reads >= 6, "the readers were found: {over} {reads}");
}

/// The apps of the notification history are the user's: the function that lists them and the one
/// that carries a change of the rules to the center log nothing, and the `apps` verb answers from
/// memory without a line.
#[test]
fn apps_never_logged() {
    let files = daemon_files();
    for name in [
        "alpheus-notify/notify/bubbles.rs",
        "alpheus-notify/notify/activation.rs",
        "alpheus-notify/notify/notice_tabs.rs",
        "alpheus-notify/notify/center/settings.rs",
        "features/settings/apply/notify.rs",
    ] {
        let code = &files.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name}")).1;
        assert!(
            !code.contains("log(") && !code.contains("log::write(") && !code.contains("println!") && !code.contains("dbg!"),
            "{name} logs"
        );
    }
    let verbs = &files.iter().find(|(n, _)| n == "features/settings/app.rs").expect("app.rs").1;
    let at = verbs.find("fn apps_reply(").expect("the apps verb's own function");
    let body = &verbs[at..verbs[at..].find("\n}\n").map_or(verbs.len(), |e| at + e)];
    assert!(!body.contains("log"), "the apps verb logs: {body}");
}

/// The readers outside the daemon (the control center, the cards, the lock) read the saved theme
/// through `ThemeSaved::read` alone: it opens without following a link and without blocking, and
/// no other call in the file opens or reads a path.
#[test]
fn the_theme_reader_opens_with_o_nofollow() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src/theme/saved/mod.rs");
    let code = production_code_without_comments(&std::fs::read_to_string(path).unwrap());
    assert!(code.contains("O_NOFOLLOW"), "the saved theme is opened without following a link");
    assert!(code.contains("O_NONBLOCK"), "and without blocking on a FIFO");
    assert_eq!(code.matches(".open(").count(), 1, "one open");
    for call in ["fs::read(", "read_to_string(", "File::open("] {
        assert!(!code.contains(call), "the saved theme is read by its one guarded open, not by {call}");
    }
}

/// Every settable key is in `docs/configuration.md`'s table of what the control center sets, with
/// the page it is drawn on, and that page's own page documents the table's rules.
#[test]
fn every_settable_key_is_documented_with_its_page() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/configuration.md")).unwrap();
    for k in alpheus_common::settings::keys::KEYS {
        let want = format!("| `{}` | {} |", k.path, k.page.title());
        assert!(text.contains(&want), "docs/configuration.md lacks the row {want}");
    }
}
