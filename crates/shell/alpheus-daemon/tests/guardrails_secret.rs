//! Where the quick panel's Wi-Fi password goes: standard input only, never an argument, never a
//! `Debug` format. Separate from `guardrails.rs`, which sits at its ceiling; the scanners are the
//! same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::{assert_moved_listed, files_under};

/// The production files of `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) (the moved-out `tests.rs` bodies left out), as `guardrails.rs` reads them.
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files::daemon_files();
    f.into_iter().filter(|(p, _)| !files::is_test_file(p)).collect()
}

/// Path of `p` relative to `src/` (and of `alpheus-base`, named `alpheus-base/<path>`).
fn relative_path(p: &Path) -> String {
    files::daemon_path(p)
}

/// The password goes to nmcli's standard input with a newline, never as an
/// argument, and its field closes (the buffer wiped) right after; nothing of the panel formats a key
/// or the secret with Debug; the buffer's only unsafe is its volatile wipe.
#[test]
fn the_wifi_password_goes_to_stdin_only_and_is_wiped_after() {
    let files = source_files();
    let raw = |name: &str| &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
    // The order of the calls is read from the code alone; the leak forms below are a word list, so
    // they keep the comments and the form appears in neither.
    let quick_spawn = production_code_without_comments(raw("features/quick/spawn.rs"));
    let body = function_body(&quick_spawn, "fn quick_spawn_secret(");
    let (input, sent) = (body.find("spawn_with_input("), body.find("password_sent()"));
    assert!(matches!((input, sent), (Some(i), Some(s)) if i < s), "handed on stdin, then the field closed: {body}");
    assert!(body.contains("b\"\\n\""), "followed by a newline: {body}");
    assert!(!body.contains(".spawn(") && !body.contains(".spawn_argv("), "never an argument: {body}");
    let names = [
        "alpheus-quick/panel/quick/mod.rs",
        "alpheus-quick/panel/quick/pace.rs",
        "alpheus-quick/panel/quick/commands.rs",
        "alpheus-quick/panel/quick/due.rs",
        "alpheus-quick/panel/quick/setters.rs",
        "alpheus-quick/panel/quick/view.rs",
        "alpheus-quick/layout/row.rs",
        "alpheus-quick/layout/line.rs",
        "alpheus-quick/layout/table.rs",
        "alpheus-quick/panel/quick/keys.rs",
        "alpheus-quick/panel/quick/pointer.rs",
        "alpheus-quick/panel/quick/follow.rs",
        "alpheus-quick/details/wifi/mod.rs",
        "alpheus-quick/details/wifi/network.rs",
        "alpheus-quick/details/wifi/secret.rs",
        "alpheus-quick/details/wifi/attempt.rs",
        "alpheus-quick/details/wifi/field.rs",
        "alpheus-quick/details/wifi/kind.rs",
        "alpheus-quick/details/wifi/outcome.rs",
        "alpheus-quick/details/wifi/pick.rs",
        "alpheus-quick/details/wifi/rows.rs",
        "alpheus-quick/details/wifi/listing.rs",
        "alpheus-quick/details/wifi/state.rs",
        "alpheus-quick/details/wifi/connect/mod.rs",
        "alpheus-quick/details/wifi/connect/keys.rs",
        "alpheus-quick/details/wifi/connect/typing.rs",
        "features/quick/app/wifi_follow.rs",
        "features/quick/app/mod.rs",
        "features/quick/app/act.rs",
        "features/quick/app/open.rs",
        "features/quick/spawn.rs",
        "alpheus-quick/layout/draw.rs",
        "shell/popup/mod.rs",
        "shell/popup/popup_close.rs",
        "shell/popup/input.rs",
        "shell/popup/menu_body.rs",
        "shell/popup/popup_body.rs",
        "shell/popup/keyboard.rs",
        "shell/popup/open.rs",
    ];
    assert_moved_listed(&names, "alpheus-quick/details/wifi", &[]);
    for name in names {
        let prod = production_code(raw(name));
        for leak in
            ["{k:?}", "{key:?}", "secret:?", "password:?", "{field:?}", "{k:#?}", "{key:#?}", "secret:#?", "password:#?", "{field:#?}"]
        {
            assert!(!prod.contains(leak), "{leak} in {name}");
        }
        // Positional forms: a `{:?}` (or `{:#?}`) whose arguments, on the rest of its line, name a key,
        // the secret, the password or the field.
        for form in ["{:?}", "{:#?}"] {
            for (at, _) in prod.match_indices(form) {
                let rest = prod[at..].lines().next().unwrap_or("");
                for word in ["key", "k)", "k,", "secret", "password", "field"] {
                    assert!(!rest.contains(word), "{word} formatted with Debug in {name}: {rest}");
                }
            }
        }
    }
    // The buffer is the common one: pinned in `guardrails_polkit.rs` too; here, what the Wi-Fi password needs of it.
    let common = std::fs::read_to_string(alpheus_common::workspace::crate_dir("alpheus-common").join("src/secret/buffer/mod.rs")).unwrap();
    let secret = production_code_without_comments(&common);
    assert_eq!(secret.matches("unsafe").count(), 3, "three unsafe blocks: the volatile write, mlock and munlock");
    assert!(secret.contains("write_volatile") && secret.contains("compiler_fence"));
    assert!(!secret.contains("derive(Debug") && !secret.contains("derive(Clone"), "no Debug and no Clone");
    // The panel's field prints a fixed word for the password and copies it only through `push`.
    let file = production_code_without_comments(raw("alpheus-quick/details/wifi/field.rs"));
    let field = &file[file.find("pub struct Field").expect("Field")..];
    assert!(field.contains(".field(\"secret\", &\"…\")") && !field.contains("derive("), "{field}");
    let copy = function_body(field, "fn clone(");
    assert!(copy.contains("secret.push(c)") && !copy.contains(".bytes().to_vec()"), "{copy}");
}

/// Where a process may keep itself dumpable: the hardening itself, the lock's two files that pass
/// it on and the lock's test binary. Anywhere else, `KeepDumpable` would let a program's memory
/// (a password) be read by the user's other processes.
const KEEP_DUMPABLE_HOMES: &[&str] = &[
    "alpheus-common/src/process/harden.rs",
    "alpheus-lock/src/lib.rs",
    "alpheus-lock/src/process/harden.rs",
    "alpheus-lock/src/bin/alpheus-lock-fake.rs",
];

/// The production files of every crate that name `KeepDumpable`, outside its homes.
fn keep_dumpable_outside_its_homes(crates: &[PathBuf]) -> Vec<String> {
    let mut found = Vec::new();
    for krate in crates {
        let src = krate.join("src");
        if !src.is_dir() {
            continue;
        }
        for (path, text) in files_under(&src) {
            let name = krate.file_name().expect("a crate's folder").to_string_lossy();
            let rel = format!("{name}/src/{}", path.strip_prefix(&src).unwrap().to_string_lossy());
            let tests_file = path.file_name().is_some_and(|n| n == "tests.rs") || rel.contains("/tests/");
            let home = KEEP_DUMPABLE_HOMES.iter().any(|h| rel.starts_with(h));
            if !home && !tests_file && production_code_without_comments(&text).contains("KeepDumpable") {
                found.push(rel);
            }
        }
    }
    found
}

#[test]
fn keep_dumpable_stays_in_its_homes() {
    let crates = alpheus_common::workspace::crate_dirs();
    assert_eq!(keep_dumpable_outside_its_homes(&crates), Vec::<String>::new(), "a process that stays dumpable outside its homes");
    // The guard bites: a crate that names it in production code is found.
    let dir = std::env::temp_dir().join(format!("alpheus-keepdump-{}", std::process::id()));
    let src = dir.join("alpheus-x/src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("main.rs"), "fn main() { let h = Hardening::KeepDumpable; }\n").unwrap();
    std::fs::write(src.join("tests.rs"), "fn t() { Hardening::KeepDumpable }\n").unwrap();
    assert_eq!(keep_dumpable_outside_its_homes(&[dir.join("alpheus-x")]), ["alpheus-x/src/main.rs"]);
    std::fs::remove_dir_all(dir).unwrap();
}
