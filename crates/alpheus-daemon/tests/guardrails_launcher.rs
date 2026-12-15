//! The launcher's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code;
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
        "features/launcher/symbols/fold.rs",
        "features/launcher/symbols/line.rs",
        "features/launcher/symbols/tables.rs",
        "features/launcher/symbols/rank.rs",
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
