//! The quick panel's no-panic guardrail, read from the daemon's sources. Separate from `guardrails.rs`,
//! which sits at its ceiling; the scanners are the same (`support/code.rs`, `support/files.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code;
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, files_under, listed};

/// Every production file of `src/` with its path under it (the `tests.rs` files gone).
fn source_files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = files_under(&src);
    assert!(files.len() > 10);
    files
        .into_iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs")))
        .map(|(p, t)| (p.strip_prefix(&src).unwrap().display().to_string(), t))
        .collect()
}

/// Files that left the daemon for `alpheus-common/src`, labelled `alpheus-common/<name>`; an unreadable one fails.
fn common_sources(names: &[&str]) -> Vec<(String, String)> {
    let read = |n: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src").join(n));
    names.iter().map(|n| (format!("alpheus-common/{n}"), read(n).unwrap_or_else(|e| panic!("{n}: {e}")))).collect()
}

/// No panic in the panel's production code.
#[test]
fn the_quick_panel_has_no_panicking_path() {
    let files = source_files();
    let names = listed(
        "features/quick",
        &[],
        [
            "features/quick/mod.rs",
            "features/quick/rows.rs",
            "features/quick/keys.rs",
            "features/quick/follow.rs",
            "features/quick/draw.rs",
            "features/quick/types.rs",
            "features/quick/bt/input.rs",
            "features/quick/app/mod.rs",
            "features/quick/app/out.rs",
            "features/quick/spawn.rs",
            "features/quick/taken.rs",
            "features/wifi/mod.rs",
            "features/wifi/attempt.rs",
            "features/wifi/rows.rs",
            "features/wifi/follow.rs",
            "features/quick/bt/mod.rs",
            "features/quick/vpn/mod.rs",
            "features/quick/dnd.rs",
            "features/battery/panel/mod.rs",
            "features/quick/shield/mod.rs",
            "features/quick/more.rs",
            "session.rs",
            "features/quick/bt_app.rs",
        ],
    );
    assert_listed(&names, "features/wifi", &[]);
    for name in names {
        let t = &files.iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
    for (n, t) in common_sources(&["toggle_state.rs", "dnd_choices.rs", "quick_argv.rs", "power_menu.rs"]) {
        assert!([".expect(", ".unwrap()", "panic!("].iter().all(|p| !production_code(&t).contains(p)), "a panic in {n}");
    }
}
