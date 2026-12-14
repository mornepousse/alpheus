//! The notepad's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// The text of one production file of `src/`, by its path under it.
fn file(name: &str) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = files_under(&src).into_iter().find(|(p, _)| p.strip_prefix(&src).is_ok_and(|r| r == Path::new(name)));
    found.unwrap_or_else(|| panic!("{name}")).1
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
