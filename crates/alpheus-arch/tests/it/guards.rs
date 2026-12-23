//! The folder guards follow the files the split moves (split-in-place §a.4). In the daemon a guard
//! that listed `features/timer` failed on a new file there until it was listed; a model that moved
//! to its own crate must not leave that sight. So every crate the daemon's tests name in `MOVED`
//! is either a family crate, whose every production file is named by the no-thread guard's lists
//! and holds no panicking call, or a row of `FOUNDATION` with its reason. A crate added to `MOVED`
//! is a family crate until a row says otherwise, and a crate the daemon links is in `MOVED` or in
//! `NOT_MOVED`: the next wave cannot move a model out of every guard without a red test.

use crate::source::{self, is_test_file, production, read, root, rust_files};
use std::collections::BTreeSet;

/// The crates of `MOVED` that hold no feature's pure files: the daemon's lower layers, which no
/// folder guard listed whole before the split. Their files that did leave a listed folder are named
/// one by one in the daemon's lists (`LEFT` in its `tests/support/files.rs`).
const FOUNDATION: &[(&str, &str)] = &[
    ("alpheus-base", "the log, the clock, the state files and the system calls: `unsafe` and file writes by design"),
    ("alpheus-config", "the configuration tree: parsed at startup, its own guards read it (guardrails_settings.rs)"),
    ("alpheus-vocab", "the shared words: plain data, capped by vocab.rs"),
    ("alpheus-compositor", "the compositor sessions: each owns its reader thread"),
    ("alpheus-sources", "the readers: each owns its thread or its child process"),
    ("alpheus-sources-dbus", "the system bus readers: they own the bus thread"),
    ("alpheus-session-bus", "the session bus: named whole by NO_THREAD_NOR_COMMAND, its panics by NOTIFY_NO_PANIC and the tray's guards"),
    (
        "alpheus-bar",
        "what the bar paints: `actions` runs the click commands and `run` starts a program (its row of THREAD_OR_COMMAND_FILES), the painter indexes its own buffers",
    ),
];

/// The crates the daemon links that took none of its files.
const NOT_MOVED: &[(&str, &str)] = &[
    ("alpheus-common", "older than the split: the executor and the backends, read by `common_sources`"),
    ("alpheus-paint", "older than the split: the painting core, shared with the lock and the card"),
    ("alpheus-surface", "the boxed surfaces' drawing: its own crate before any feature moved, no feature's model"),
];

/// A family crate's files that may hold a panicking call: `(file, reason, date)`. A debt list: a row
/// is removed when its file is fixed, none is added without the owner's word.
const MAY_PANIC: &[(&str, &str, &str)] = &[];

const PANICS: [&str; 4] = [".unwrap()", ".expect(", "panic!(", "unreachable!("];

/// The string literals of the array constant `name` in the source `src`.
fn literals(src: &str, name: &str) -> Vec<String> {
    let m = source::mask(src);
    let at = m.code.find(&format!("const {name}:")).unwrap_or_else(|| panic!("const {name}"));
    let end = at + m.code[at..].find("\n];").unwrap_or_else(|| panic!("the end of {name}"));
    let (mut out, mut from) = (Vec::new(), at);
    while let Some(q) = m.code[from..end].find('"').map(|q| from + q) {
        let close = q + 1 + m.code[q + 1..].find('"').expect("a closed literal");
        out.extend(source::literal_at(&m, q));
        from = close + 1;
    }
    out
}

/// Whether the list entry names the file: a folder entry (ending in `/`) names every file under it.
fn names(entry: &str, file: &str) -> bool {
    if entry.ends_with('/') { file.starts_with(entry) } else { entry == file }
}

/// The production files of a crate, named `<crate>/<path under its src/>`, with their text.
fn files_of(krate: &str) -> Vec<(String, String)> {
    let src = root().join("crates").join(krate).join("src");
    let found: Vec<(String, String)> = rust_files(&src)
        .into_iter()
        .map(|p| (p.strip_prefix(&src).expect("under src").to_string_lossy().into_owned(), p))
        .filter(|(rel, _)| !is_test_file(rel))
        .map(|(rel, p)| (format!("{krate}/{rel}"), read(&p)))
        .collect();
    assert!(!found.is_empty(), "{krate} has no source file");
    found
}

/// What is wrong with the family crates' `files`: one outside both of the no-thread guard's lists,
/// one with a panicking call in its production code and no row in `may_panic`.
fn faults(files: &[(String, String)], no_thread: &[String], spawns: &[String], may_panic: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, text) in files {
        if !no_thread.iter().chain(spawns).any(|e| names(e, name)) {
            out.push(format!("{name} is in neither NO_THREAD_NOR_COMMAND nor THREAD_OR_COMMAND_FILES"));
        }
        let code = production(text).code;
        if let (Some(p), false) = (PANICS.iter().find(|p| code.contains(**p)), may_panic.contains(&name.as_str())) {
            out.push(format!("{p} in {name}'s production code"));
        }
    }
    out
}

fn daemon_tests(file: &str) -> String {
    read(&root().join("crates/alpheus-daemon/tests").join(file))
}

#[test]
fn every_file_of_a_family_crate_is_under_the_no_thread_and_no_panic_guards() {
    let moved = literals(&daemon_tests("support/files.rs"), "MOVED");
    assert!(moved.len() >= 15, "MOVED was not read: {moved:?}");
    let lists = daemon_tests("support/thread_lists.rs");
    let no_thread = literals(&lists, "NO_THREAD_NOR_COMMAND");
    // Each row is `(file, reason)`: the files are the literals that end in `.rs` or `/`.
    let spawns: Vec<String> =
        literals(&lists, "THREAD_OR_COMMAND_FILES").into_iter().filter(|l| l.ends_with(".rs") || l.ends_with('/')).collect();
    assert!(no_thread.len() > 50 && spawns.len() > 5, "the no-thread lists were not read");
    for (name, why) in FOUNDATION.iter().chain(NOT_MOVED) {
        assert!(!why.trim().is_empty(), "{name} has no reason");
    }
    for (name, _) in FOUNDATION {
        assert!(moved.iter().any(|m| m == name), "FOUNDATION names {name}, which MOVED does not");
    }
    let family: Vec<&String> = moved.iter().filter(|m| !FOUNDATION.iter().any(|(f, _)| f == m)).collect();
    assert!(family.len() >= 7, "the family crates were not found: {family:?}");
    let files: Vec<(String, String)> = family.iter().flat_map(|k| files_of(k)).collect();
    let may_panic: Vec<&str> = MAY_PANIC.iter().map(|(file, _, _)| *file).collect();
    for (file, why, date) in MAY_PANIC {
        assert!(!why.trim().is_empty() && !date.trim().is_empty(), "{file}: a debt row has a reason and a date");
        let text = files.iter().find(|(n, _)| n == file).unwrap_or_else(|| panic!("MAY_PANIC names {file}, which is no file")).1.clone();
        assert!(PANICS.iter().any(|p| production(&text).code.contains(p)), "{file} no longer panics: remove its row");
    }
    assert_eq!(
        faults(&files, &no_thread, &spawns, &may_panic),
        Vec::<String>::new(),
        "list the file in the daemon's thread lists, and fix the call"
    );
}

#[test]
fn every_crate_the_daemon_links_is_moved_or_says_why_not() {
    let moved = literals(&daemon_tests("support/files.rs"), "MOVED");
    let manifest: toml::Table = read(&root().join("crates/alpheus-daemon/Cargo.toml")).parse().expect("the daemon's Cargo.toml");
    let linked: BTreeSet<&String> =
        manifest["dependencies"].as_table().expect("dependencies").keys().filter(|k| k.starts_with("alpheus-")).collect();
    assert!(linked.len() >= 15, "the daemon's crates were not read: {linked:?}");
    for krate in linked {
        let known = moved.contains(krate) || NOT_MOVED.iter().any(|(n, _)| n == krate);
        assert!(known, "{krate} is linked by the daemon: name it in MOVED (tests/support/files.rs), or in NOT_MOVED with a reason");
    }
}

#[test]
fn the_guard_reading_bites() {
    let src = "pub const LIST: &[&str] = &[\n    // \"not/this.rs\"\n    \"a/lib.rs\",\n    \"a/model/\",\n];\npub const ROWS: &[(&str, &str)] = &[\n    (\"a/run.rs\", \"spawns `x`\"),\n];\n";
    let list = literals(src, "LIST");
    assert_eq!(list, ["a/lib.rs", "a/model/"]);
    let rows: Vec<String> = literals(src, "ROWS").into_iter().filter(|l| l.ends_with(".rs")).collect();
    assert_eq!(rows, ["a/run.rs"]);
    let file = |name: &str, text: &str| (name.to_string(), text.to_string());
    let files = [
        file("a/lib.rs", "pub mod model;"),
        file("a/model/mod.rs", "fn f() {}\n#[cfg(test)]\nmod tests { fn t() { None::<u8>.unwrap(); } }"),
        file("a/run.rs", "// .unwrap() in a comment\nfn f() { \".expect(\"; }"),
        file("a/new.rs", "fn f() {}"),
        file("a/model/deep/bad.rs", "fn f() { None::<u8>.unwrap(); }"),
        file("a/model/owed.rs", "fn f() { panic!(\"x\") }"),
    ];
    assert_eq!(
        faults(&files, &list, &rows, &["a/model/owed.rs"]),
        ["a/new.rs is in neither NO_THREAD_NOR_COMMAND nor THREAD_OR_COMMAND_FILES", ".unwrap() in a/model/deep/bad.rs's production code"]
    );
}
