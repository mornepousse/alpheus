//! The notepad's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// The text of one production file of `src/`, by its path under it.
fn file(name: &str) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = files_under(&src).into_iter().find(|(p, _)| p.strip_prefix(&src).is_ok_and(|r| r == Path::new(name)));
    found.unwrap_or_else(|| panic!("{name}")).1
}

/// The production files of `src/` (the moved-out `tests.rs` bodies left out), as `guardrails.rs` reads them.
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(f.len() > 10);
    f.into_iter().filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs")).collect()
}

/// Path of `p` relative to `src/`.
fn relative_path(p: &Path) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    p.strip_prefix(&root).expect("path outside src/").to_string_lossy().into_owned()
}

/// Quick notes: a click that ticks a box is an edit like a typed one: it starts the save's clock and
/// syncs the timer. No fake seat exists to press the pointer, so this reads the source.
#[test]
fn a_notes_click_starts_the_save_clock() {
    let prod = production_code_without_comments(&file("features/notes/surface.rs"));
    let body = function_body(&prod, "pub(crate) fn notes_pointer(");
    let click = body.find("open.model.click(").expect("a left press clicks the model");
    let after = &body[click..];
    let stamp = after.find("stamp_dirty()").expect("a click stamps the save clock");
    let sync = after.find("notes_timer_sync()").expect("a click syncs the save timer");
    assert!(stamp < sync, "the clock is stamped before the timer is synced");
}

/// Quick notes: the pad runs one command, the copy program, with the selection on its standard
/// input; nothing else is started from `src/features/notes/`.
#[test]
fn the_notes_spawn_only_the_copy_command() {
    let mut seen = 0;
    for (p, t) in source_files() {
        let name = relative_path(&p);
        if !name.starts_with("features/notes/") {
            continue;
        }
        seen += 1;
        // The forbidden calls are a word list: the comments stay, so the token appears in neither.
        let with_comments = production_code(&t);
        for never in [".spawn(", ".capture(", ".stream(", ".run(", ".run_silent("] {
            assert!(!with_comments.contains(never), "{never} in {name}");
        }
        // The count and the body are read from the code alone.
        let prod = production_code_without_comments(&t);
        let n = prod.matches("spawn_with_input(").count();
        if name == "features/notes/app.rs" {
            assert_eq!(n, 1, "one spawn_with_input in features/notes/app.rs");
            let body = function_body(&prod, "fn copy_call(");
            assert!(body.contains("spawn_with_input("), "the one spawn is copy_call's: {body}");
        } else {
            assert_eq!(n, 0, "spawn_with_input in {name}");
        }
    }
    assert!(seen >= 8, "the notes files were found: {seen}");
}
