//! The rule rows' tests that the judge writes itself: rules a text scan can hold without reaching
//! into the daemon (R-33's one signalling file and test `proc_dir`, R-37's frozen harness lines).

use std::collections::BTreeMap;

use crate::source::{self, Masked, members, read, root};
use crate::tripwires::production_files;

/// The plain string literals of a masked file, in order.
pub fn literals(m: &Masked) -> Vec<String> {
    let quotes: Vec<usize> = m.code.match_indices('"').map(|(k, _)| k).collect();
    quotes.chunks(2).filter_map(|pair| source::literal_at(m, pair[0])).collect()
}

/// The lines the headless harness waits for and the owner reads (core inventory §16): an
/// interface, frozen. Each is inside a literal of the daemon's production code. `sound source
/// down` is no literal: it is `source down` prefixed with the source's name (`sources/compositor.rs`).
const HARNESS_LINES: &[&str] = &[
    "bar placed on",
    "bar removed from",
    "launcher socket ready",
    "shutdown",
    "end of session",
    "already running",
    "source down",
    "keyboard released (",
    "keyboard lost (",
    "compositor: ",
    "theme: ",
];

/// The frozen lines no literal of `files` starts with.
fn absent_lines<'a>(files: impl Iterator<Item = &'a Masked>) -> Vec<&'static str> {
    let all: Vec<String> = files.flat_map(literals).collect();
    HARNESS_LINES.iter().filter(|l| !all.iter().any(|s| s.contains(*l))).copied().collect()
}

#[test]
fn the_harness_lines_exist() {
    let files = production_files();
    // The daemon and the reader crates cut from it: `source down` is logged by the supervisors, which
    // sit in `alpheus-sources` and `alpheus-sources-dbus` since wave B.
    let family = ["crates/alpheus-daemon/", "crates/alpheus-sources/", "crates/alpheus-sources-dbus/"];
    let daemon = files.iter().filter(|(p, _)| family.iter().any(|f| p.starts_with(f))).map(|(_, m)| m);
    assert_eq!(absent_lines(daemon), Vec::<&str>::new(), "a frozen harness line was renamed or removed");
}

const SIGNAL_CALLS: &[&str] = &["libc::kill(", "SYS_pidfd_send_signal", "killpg(", ".kill()"];

/// Per crate, the production files that send a signal: more than one in a crate is a fault.
fn signalling_files(files: &BTreeMap<String, Masked>) -> Vec<String> {
    let mut per_crate: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (path, m) in files {
        if SIGNAL_CALLS.iter().any(|c| m.code.contains(c)) {
            let krate = path.split('/').nth(1).unwrap_or("");
            per_crate.entry(krate).or_default().push(path);
        }
    }
    per_crate.into_iter().filter(|(_, f)| f.len() > 1).map(|(c, f)| format!("{c} signals from {f:?}")).collect()
}

#[test]
fn a_signal_is_sent_by_one_file() {
    let files = production_files();
    assert_eq!(signalling_files(&files), Vec::<String>::new());
    let daemon: Vec<&String> = files.keys().filter(|p| p.starts_with("crates/alpheus-daemon/")).collect();
    assert!(!daemon.is_empty(), "the scan read the daemon");
}

/// A test that hands the daemon a `proc_dir` outside its temporary folder points the kill list at
/// the machine's processes (an agent once SIGTERMed a real Firefox that way).
fn proc_dir_faults(path: &str, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        let literal_proc = t.contains("proc_dir = \"/proc") || t.contains("proc_dir = \\\"/proc");
        let bound =
            t.strip_prefix("let proc_dir = ").filter(|e| !(e.contains("runtime.join(") || e.contains("root.join(") || e.contains("tmp")));
        if literal_proc || bound.is_some() {
            out.push(format!("{path}:{}: {t}", n + 1));
        }
    }
    out
}

#[test]
fn a_test_proc_dir_is_under_the_temp_dir() {
    let root = root();
    let mut faults = Vec::new();
    for (_, dir) in members(&root) {
        for p in source::rust_files(&dir.join("tests")) {
            let rel = p.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
            faults.extend(proc_dir_faults(&rel, &source::mask(&read(&p)).text));
        }
    }
    assert_eq!(faults, Vec::<String>::new());
    let harness = read(&root.join("crates/alpheus-daemon/tests/common/mod.rs"));
    for folder in ["runtime.join(\"privacy-proc\")", "runtime.join(\"timer-proc\")"] {
        assert!(harness.contains(folder), "the harness's proc folders are under its runtime directory: {folder}");
    }
}

#[test]
fn the_pinned_scans_bite() {
    let renamed = source::production("fn f() { log(\"bar placed at\"); }");
    assert!(absent_lines(std::iter::once(&renamed)).contains(&"bar placed on"));
    let mut two = BTreeMap::new();
    two.insert("crates/x/src/a.rs".to_string(), source::production("fn a() { unsafe { libc::kill(1, 15) }; }"));
    two.insert("crates/x/src/b.rs".to_string(), source::production("fn b(c: Child) { c.kill() }"));
    two.insert("crates/x/src/c.rs".to_string(), source::production("// libc::kill( in a comment\nfn c() {}"));
    assert_eq!(signalling_files(&two).len(), 1);
    let bad =
        "let proc_dir = PathBuf::from(\"/proc\");\nlet toml = \"proc_dir = \\\"/proc\\\"\";\nlet proc_dir = sway.runtime.join(\"proc\");";
    assert_eq!(proc_dir_faults("t.rs", bad).len(), 2);
}
