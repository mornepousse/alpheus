use super::*;
use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::state::activation::Activation;
use crate::state::file_action::FileAction;
use crate::state::origin::Origin;
use crate::state::queries::keeps::keeps;
use crate::tools::nav::tool_action::ToolAction;
use alpheus_base::files::testing::TempDir;
use std::os::unix::fs::PermissionsExt;

fn app() -> Activation {
    Activation::App { index: 0, action: None }
}

fn kept(q: &str, mode: Mode) -> bool {
    keeps(q, mode, false, Origin::Apps, Some(Source::App(0)), &app(), false)
}

/// A temporary folder closed to others, as the state folder is (`state_file` refuses any other).
fn private(name: &str) -> TempDir {
    let d = TempDir::new(name);
    std::fs::set_permissions(&*d, std::fs::Permissions::from_mode(0o700)).unwrap();
    d
}

fn rows(q: &Queries) -> Vec<&str> {
    q.rows().iter().map(String::as_str).collect()
}

#[test]
fn keeps_table() {
    for mode in [Mode::All, Mode::Apps, Mode::Windows, Mode::Commands, Mode::Files] {
        assert!(kept("firefox", mode), "{mode:?}");
    }
    for mode in [Mode::Script, Mode::Calc, Mode::Clipboard, Mode::Tools, Mode::Processes] {
        assert!(!kept("firefox", mode), "{mode:?}");
    }
    assert!(!kept(" firefox", Mode::All), "a leading space opts out");
    assert!(!kept("", Mode::All), "nothing typed");
    assert!(kept(&"a".repeat(QUERY_MAX), Mode::All));
    assert!(!kept(&"a".repeat(QUERY_MAX + 1), Mode::All), "257 bytes");
    let k = |by_prefix, origin, source, act: &Activation, prefixed| keeps("firefox", Mode::All, by_prefix, origin, source, act, prefixed);
    let a = app();
    assert!(k(false, Origin::Apps, Some(Source::App(0)), &a, false));
    assert!(!k(false, Origin::Apps, Some(Source::Search), &a, true), "?cats: a prefix");
    assert!(!k(true, Origin::Apps, Some(Source::App(0)), &a, false), "Commands entered by >");
    assert!(!k(false, Origin::Other, Some(Source::App(0)), &a, false), "dmenu, script, --password");
    assert!(!k(false, Origin::Tools, Some(Source::App(0)), &a, false));
    assert!(!k(false, Origin::Apps, Some(Source::Calc), &Activation::Copy { text: "4".into(), record: None }, false), "a calculator row");
    assert!(k(false, Origin::Apps, Some(Source::File(0)), &Activation::File { index: 0, action: FileAction::Open }, false));
    for no in [
        Activation::Shell { text: "ls".into(), terminal: false },
        Activation::Choose { text: "x".into(), line: None },
        Activation::Clip { id: 1 },
        Activation::Tool(ToolAction::Builtin { index: 0, choice: None, text: None }),
    ] {
        assert!(!k(false, Origin::Apps, Some(Source::App(0)), &no, false), "{no:?}");
    }
}

#[test]
fn record_dedupes_and_bounds() {
    let mut q = Queries { rows: Vec::new(), limit: 3 };
    for s in ["a", "b", "c", "a", "d"] {
        q.record(s);
    }
    assert_eq!(rows(&q), ["d", "a", "c"]);
    let mut roomy = Queries { rows: Vec::new(), limit: 5 };
    for s in ["a", "b", "a"] {
        roomy.record(s);
    }
    assert_eq!(rows(&roomy), ["a", "b"], "a repeat moves up, never doubles");
    q.record("bad\nline");
    q.record("");
    q.record(&"x".repeat(QUERY_MAX + 1));
    assert_eq!(rows(&q), ["d", "a", "c"], "a query that would break the file is refused");
    q.forget("a");
    assert_eq!(rows(&q), ["d", "c"]);
}

#[test]
fn off_creates_no_file() {
    let d = TempDir::new("queries-off");
    let path = d.join("alpheus").join(FILE_NAME);
    let mut q = Queries::load(&path, 0);
    q.record("firefox");
    q.save(&path).unwrap();
    assert!(q.rows().is_empty());
    assert_eq!(std::fs::read_dir(&*d).unwrap().count(), 0, "not even the folder");
    // Not opened: a directory in its place would fail loudly.
    std::fs::create_dir_all(&path).unwrap();
    assert!(Queries::load(&path, 0).rows().is_empty());
}

#[test]
fn saved_0600_and_atomic() {
    let d = TempDir::new("queries-save");
    let dir = d.join("alpheus");
    let path = dir.join(FILE_NAME);
    let mut q = Queries::load(&path, 10);
    assert!(q.rows().is_empty(), "absent: empty");
    q.record("one");
    q.record("two");
    q.save(&path).unwrap();
    q.record("three");
    q.save(&path).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, [std::ffi::OsString::from(FILE_NAME)], "no temporary left");
    assert_eq!(rows(&Queries::load(&path, 10)), ["three", "two", "one"]);
    assert_eq!(rows(&Queries::load(&path, 2)), ["three", "two"], "the limit bounds the read");
}

#[test]
fn load_skips_long_and_control_lines() {
    let d = private("queries-load");
    let path = d.join(FILE_NAME);
    let long = "l".repeat(QUERY_MAX + 1);
    let text = format!("good\n{long}\nbad\ttab\nbad\u{1b}esc\n\nsecond\ngood\n");
    std::fs::write(&path, text).unwrap();
    assert_eq!(rows(&Queries::load(&path, 10)), ["good", "second"]);
    std::fs::write(&path, b"ok\n\xff\xfe\nnext\n").unwrap();
    assert_eq!(rows(&Queries::load(&path, 10)), ["ok", "next"], "invalid UTF-8 skipped");
}

#[test]
fn load_reads_at_most_limit_lines_worth_of_bytes() {
    let d = private("queries-cap");
    let path = d.join(FILE_NAME);
    let line = format!("{}\n", "q".repeat(QUERY_MAX));
    std::fs::write(&path, line.repeat(5)).unwrap();
    // One line is allowed: the cut line is never taken half.
    let q = Queries::load(&path, 1);
    assert_eq!(q.rows().len(), 1);
    assert_eq!(q.rows()[0].len(), QUERY_MAX);
}

#[test]
fn save_removes_the_temporaries_of_dead_processes() {
    let d = private("queries-stale");
    let path = d.join(FILE_NAME);
    let dead = d.join(format!(".{FILE_NAME}.4294967290"));
    let live = d.join(format!(".{FILE_NAME}.1"));
    let other = d.join(".launcher-other.4294967290");
    for f in [&dead, &live, &other] {
        std::fs::write(f, "forgotten\n").unwrap();
    }
    let mut q = Queries { rows: Vec::new(), limit: 3 };
    q.record("a");
    q.save(&path).unwrap();
    assert!(!dead.exists(), "a crash leftover of a dead process holds a forgotten query");
    assert!(live.exists(), "a running process's temporary is not ours to remove");
    assert!(other.exists(), "only this file's temporaries");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\n");
}
