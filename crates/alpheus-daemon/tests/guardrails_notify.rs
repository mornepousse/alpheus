//! The notification service's guardrails that read the daemon's sources (I9): only
//! `NotifyService` posts a bubble, and the bubbles and the panel are synced from the root's one
//! pass. The scanners are the same as `guardrails.rs` (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// The production files of `src/` (the moved-out `tests.rs` bodies left out).
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(f.len() > 10);
    f.into_iter().filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs") && n != "tests")).collect()
}

fn relative_path(p: &Path) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    p.strip_prefix(&root).expect("path outside src/").to_string_lossy().into_owned()
}

/// Files outside `allowed` that contain one of `words` (production code, comments removed).
fn files_naming(words: &[&str], allowed: &[&str]) -> Vec<String> {
    source_files()
        .into_iter()
        .filter(|(p, _)| !allowed.iter().any(|a| relative_path(p).starts_with(a)))
        .filter(|(_, text)| {
            let code = production_code_without_comments(text);
            words.iter().any(|w| code.contains(w))
        })
        .map(|(p, _)| relative_path(&p))
        .collect()
}

/// A notice reaches the centre only through `NotifyService`: no feature calls the centre's
/// `notify` or runs a closure on the server by itself.
#[test]
fn only_the_notify_service_posts_a_bubble() {
    let posting = files_naming(
        &[".notify(", ".notify_exempt(", ".notifications_do("],
        &["features/notify/service/", "features/notify/mod.rs", "features/notify/tests/", "session_bus/"],
    );
    assert!(posting.is_empty(), "these files post or act on the server themselves: {posting:?}");
}

/// The bubbles and the panel are synced from the root's pass (`App::notify_pass`, run twice by
/// `main_loop`), never by a feature after its own change, and not by the bus fan-out either (its
/// steps only mark the service changed): only the bubbles' own surface code and the pass call
/// `bubbles_sync`, and the pass holds each sync once.
#[test]
fn the_bubbles_are_synced_from_the_root_pass() {
    let syncing = files_naming(&["bubbles_sync()"], &["features/notify/bubbles_surface.rs", "startup/bus/mod.rs"]);
    assert!(syncing.is_empty(), "these files sync the bubbles themselves: {syncing:?}");
    let files = source_files();
    let code = |rel: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == rel).unwrap_or_else(|| panic!("{rel}")).1)
    };
    let bus = code("startup/bus/mod.rs");
    let pass = function_body(&bus, "fn notify_pass(");
    for needed in ["notify::refresh(", "bubbles_sync()", "panel_refresh()"] {
        assert_eq!(pass.matches(needed).count(), 1, "the pass holds `{needed}` once: {pass}");
    }
    assert_eq!(bus.matches("bubbles_sync()").count(), 1, "the fan-out does not sync, only the pass does");
    assert_eq!(bus.matches("panel_refresh()").count(), 1, "the fan-out does not refresh the panel, only the pass does");
    let root = code("startup/mod.rs");
    let main_loop = function_body(&root, "fn main_loop(");
    let first = main_loop.find("state.notify_pass()").expect("the loop runs the pass");
    let settle = main_loop.find("settle(").expect("the loop settles");
    let last = main_loop.rfind("state.notify_pass()").expect("the loop runs the pass");
    assert!(first < settle && settle < last, "the pass runs before the settle and again after it: {main_loop}");
}

/// A click on a notice with an owner is routed by the root's one match: the timer's warning to its
/// Cancel, the portal's bubble to its page.
#[test]
fn a_click_is_routed_to_the_owner_by_the_roots_match() {
    let files = source_files();
    let surface = production_code_without_comments(
        &files.iter().find(|(p, _)| relative_path(p) == "features/notify/bubbles_surface.rs").expect("bubbles_surface.rs").1,
    );
    let body = function_body(&surface, "pub(crate) fn notify_activate(");
    let flat: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("(NoticeOwner::Timer, id, own)) if self.timer.warning_clicked(id, own) => self.shutdown_notice_clicked()"),
        "{body}"
    );
    assert!(flat.contains("(NoticeOwner::Portal, id, _)) if invoked => self.portal.clicked(id, &*self.exec)"), "{body}");
}
