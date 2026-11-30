//! A ratchet on file size: a production `.rs` file stays under 800 lines and a test file under
//! 1 500. A file over its class ceiling today is listed with its current size as its own
//! ceiling; an entry only goes down, and a big file is split, never its ceiling raised.

use std::path::{Path, PathBuf};

#[path = "support/files.rs"]
mod files;
use files::files_under;

const PRODUCTION_CEILING: usize = 800;
const TEST_CEILING: usize = 1500;
/// How far a listed size may sit above the file's real size before the entry must be lowered.
const SLACK: usize = 50;

/// Production files over the ceiling, with their own ceiling (workspace-relative path, lines).
const PRODUCTION_LISTED: &[(&str, usize)] = &[
    ("crates/alpheus-daemon/src/config.rs", 1980),
    ("crates/alpheus-daemon/src/launcher/emoji/table.rs", 1919),
    ("crates/alpheus-daemon/src/sources/resources.rs", 1901),
    ("crates/alpheus-daemon/src/launcher/model.rs", 1832),
    ("crates/alpheus-daemon/src/quick/mod.rs", 1771),
    ("crates/alpheus-daemon/src/wayland.rs", 1761),
    ("crates/alpheus-daemon/src/popup.rs", 1505),
    ("crates/alpheus-launch/src/lib.rs", 1286),
    ("crates/alpheus-daemon/src/launcher/host.rs", 1235),
    ("crates/alpheus-daemon/src/sources/dbus/dbusrs_bus.rs", 1215),
    ("crates/alpheus-daemon/src/launcher/surface.rs", 1185),
    ("crates/alpheus-center/src/app/mod.rs", 1154),
    ("crates/alpheus-common/src/theme/presets.rs", 1135),
    ("crates/alpheus-daemon/src/timer/app.rs", 1132),
    ("crates/alpheus-daemon/src/watch.rs", 1112),
    ("crates/alpheus-daemon/src/power/mod.rs", 1088),
    ("crates/alpheus-common/src/launcher_ipc.rs", 1083),
    ("crates/alpheus-common/src/exec.rs", 1080),
    ("crates/alpheus-center/src/app/displays.rs", 1034),
    ("crates/alpheus-daemon/src/quick/app.rs", 1029),
    ("crates/alpheus-daemon/src/sources/dbus/bt_act.rs", 1012),
    ("crates/alpheus-daemon/src/quick/wifi.rs", 998),
    ("crates/alpheus-daemon/src/startup.rs", 987),
    ("crates/alpheus-daemon/src/painter/shape_tests.rs", 966),
    ("crates/alpheus-daemon/src/launcher/view.rs", 947),
    ("crates/alpheus-daemon/src/notify/mod.rs", 931),
    ("crates/alpheus-daemon/src/outputs/app.rs", 929),
    ("crates/alpheus-daemon/src/launcher/matching.rs", 916),
    ("crates/alpheus-daemon/src/session_bus/codec.rs", 916),
    ("crates/alpheus-daemon/src/launcher/tools/nav.rs", 911),
    ("crates/alpheus-daemon/src/quick/bt.rs", 888),
    ("crates/alpheus-common/src/diagnostics/report.rs", 833),
    ("crates/alpheus-common/src/displays/profiles.rs", 829),
    ("crates/alpheus-daemon/src/launcher/tools/app.rs", 827),
];

/// Test files over the ceiling (`guardrails.rs` stays whole: the one permanent exception), with their own ceiling (workspace-relative path, lines).
const TEST_LISTED: &[(&str, usize)] = &[
    ("crates/alpheus-daemon/tests/headless_session.rs", 10578),
    ("crates/alpheus-daemon/tests/guardrails.rs", 7300),
    ("crates/alpheus-daemon/tests/memory.rs", 6164),
    ("crates/alpheus-daemon/src/launcher/model/tests.rs", 2811),
    ("crates/alpheus-daemon/tests/common/mod.rs", 2716),
    ("crates/alpheus-daemon/src/quick/tests.rs", 2412),
    ("crates/alpheus-daemon/src/launcher/view/tests.rs", 2360),
    ("crates/alpheus-daemon/src/sources/dbus/tests.rs", 1883),
    ("crates/alpheus-daemon/src/painter/tests.rs", 1788),
    ("crates/alpheus-daemon/src/config/tests.rs", 1571),
    ("crates/alpheus-daemon/tests/tray_private_bus.rs", 1518),
];

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Production,
    Test,
}

struct Source {
    rel: String,
    class: Class,
    lines: usize,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `.rs` file under `crates/*/src` and `crates/*/tests`, classed. A test file is any file
/// under `tests/` or named `tests.rs` under `src/`; the rest of `src/` is production.
fn sources(root: &Path) -> Vec<Source> {
    let mut out = Vec::new();
    for krate in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
        for (sub, whole_dir_is_test) in [("src", false), ("tests", true)] {
            let dir = krate.path().join(sub);
            if !dir.is_dir() {
                continue;
            }
            for (path, text) in files_under(&dir) {
                let is_test = whole_dir_is_test || path.file_name().is_some_and(|n| n == "tests.rs");
                out.push(Source {
                    rel: path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"),
                    class: if is_test { Class::Test } else { Class::Production },
                    lines: text.lines().count(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

fn check(class: Class, ceiling: usize, listed: &[(&str, usize)]) -> Vec<String> {
    sources(&root())
        .into_iter()
        .filter(|s| s.class == class)
        .filter_map(|s| {
            let own = listed.iter().find(|(p, _)| *p == s.rel).map_or(ceiling, |(_, n)| *n);
            (s.lines > own)
                .then(|| format!("{} has {} lines, over its ceiling of {own}: split the file, never raise the ceiling", s.rel, s.lines))
        })
        .collect()
}

#[test]
fn the_walker_sees_every_crate() {
    let all = sources(&root());
    for krate in ["alpheus", "alpheus-center", "alpheus-common", "alpheus-daemon", "alpheus-launch", "alpheus-paint", "alpheus-surface"] {
        let prefix = format!("crates/{krate}/src/");
        assert!(
            all.iter().any(|s| s.class == Class::Production && s.rel.starts_with(&prefix)),
            "no production file found under {prefix}: the walk is looking in the wrong place"
        );
    }
    assert!(all.iter().any(|s| s.class == Class::Test), "no test file found");
}

#[test]
fn no_production_file_exceeds_its_ceiling() {
    let over = check(Class::Production, PRODUCTION_CEILING, PRODUCTION_LISTED);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn no_test_file_exceeds_its_ceiling() {
    let over = check(Class::Test, TEST_CEILING, TEST_LISTED);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_ceiling_lists_hold_no_stale_entry() {
    let all = sources(&root());
    let mut stale = Vec::new();
    for (class, ceiling, listed) in [(Class::Production, PRODUCTION_CEILING, PRODUCTION_LISTED), (Class::Test, TEST_CEILING, TEST_LISTED)] {
        for (path, size) in listed {
            match all.iter().find(|s| s.rel == *path) {
                None => stale.push(format!("{path} is listed but does not exist or is not in this class: remove the entry")),
                Some(s) if s.class != class => stale.push(format!("{path} is listed in the wrong class: move or remove the entry")),
                Some(s) if s.lines <= ceiling => stale.push(format!("{path} has {} lines, under {ceiling}: remove the entry", s.lines)),
                Some(s) if *size > s.lines + SLACK => {
                    stale.push(format!("{path} has {} lines, listed at {size}: lower it to {}", s.lines, s.lines));
                }
                Some(_) => {}
            }
        }
    }
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}
