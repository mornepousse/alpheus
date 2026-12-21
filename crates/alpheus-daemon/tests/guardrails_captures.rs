//! The captures' guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// The production files of `src/` (the moved-out `tests.rs` bodies left out), as `guardrails.rs` reads them.
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(f.len() > 10);
    f.into_iter().filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs"))).collect()
}

/// Path of `p` relative to `src/`.
fn relative_path(p: &Path) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    p.strip_prefix(&root).expect("path outside src/").to_string_lossy().into_owned()
}

/// One capture file's text, by its path under `src/`.
fn captures_file(name: &str) -> String {
    let files = source_files();
    files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1.clone()
}

/// A picker that cannot open (no shared buffer) fails its capture, critical: it is never answered as
/// the user's silent cancel.
#[test]
fn a_picker_that_cannot_open_fails_its_capture() {
    let pick = production_code_without_comments(&captures_file("features/captures/pick_app/mod.rs"));
    let open = function_body(&pick, "pub(crate) fn pick_open(");
    let refused = open.find("SlotPool::new(").expect("the pool is made at open");
    let answer = open[refused..].find("capture_picked(").map(|i| &open[refused + i..]).expect("a refused pool is answered");
    assert!(answer.starts_with("capture_picked(generation, PickAnswer::Failed)"), "{}", &answer[..60.min(answer.len())]);
}

/// The frozen frame lives in the open picker only: it is made into a `Shot` in one place, the
/// picker's open, and goes with the picker at its close, which gives the pages back. The picker's
/// answer never asks for a frame.
#[test]
fn the_picker_frame_is_kept_only_while_the_picker_is_open() {
    for (p, t) in source_files() {
        let name = relative_path(&p);
        let code = production_code_without_comments(&t);
        let n = code.matches("Shot::new(").count();
        if name == "features/captures/pick_app/mod.rs" {
            assert_eq!(n, 1, "one Shot, made at the picker's open");
            assert!(function_body(&code, "pub(crate) fn pick_open(").contains("Shot::new("));
        } else if name != "features/captures/pick/mod.rs" {
            assert_eq!(n, 0, "a Shot made in {name}");
        }
    }
    let pick = production_code_without_comments(&captures_file("features/captures/pick_app/mod.rs"));
    let close = function_body(&pick, "pub(crate) fn pick_close(");
    let dropped = close.find("drop(open)").expect("the picker, its frame with it, is dropped");
    let released = close.find("release_memory()").expect("the pages are given back");
    let answered = close.find("capture_picked(").expect("the capture is told");
    assert!(dropped < released && released < answered, "dropped, given back, then answered");
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    let picked = function_body(&app, "pub(crate) fn capture_picked(");
    for p in ["capture_grab", "capture_output", "Step::Grab"] {
        assert!(!picked.contains(p), "the picker's answer reaches {p}");
    }
    assert!(function_body(&app, "fn capture_frame(").contains("Step::Pick => self.pick_open(frame, generation)"));
}

/// The notice of an ending is told the capture that ended (its scope and its goal), so a pick's failure
/// says "Colour picker" and a recognition's "Text from area", not "Screenshot"; a recording's notice
/// is always the recording's, whatever capture ran while it recorded.
#[test]
fn a_capture_notice_is_told_its_scope() {
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert!(function_body(&app, "fn capture_finish(").contains("notice(&finish, self.capture.flow.last_job())"));
    assert!(function_body(&app, "fn capture_recording_notify(").contains("notice(&finish, RECORD_JOB)"));
    assert_eq!(app.matches("notice(&").count(), 2, "one place makes a capture's notice, one a recording's");
}

/// A picker never outlives its capture, nor is replaced while open: a capture reset (a panic in the
/// capture's glue) drops an open picker and its frame without answering the flow it is resetting,
/// and a picker opened over another closes the old one first (its answer is the old capture's,
/// which the flow ignores).
#[test]
fn a_picker_never_outlives_its_capture() {
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert!(function_body(&app, "fn capture_reset(").contains("self.pick_discard()"), "the reset drops the picker");
    let pick = production_code_without_comments(&captures_file("features/captures/pick_app/mod.rs"));
    let discard = function_body(&pick, "pub(crate) fn pick_discard(");
    assert!(discard.contains("self.pick.take()") && discard.contains("release_memory()"), "{discard}");
    for p in ["capture_picked", "capture_guarded", "flow"] {
        assert!(!discard.contains(p), "the discard reaches {p}: the reset would re-enter the flow");
    }
    let open = function_body(&pick, "pub(crate) fn pick_open(");
    let closed = open.find("self.pick_close(PickClose::Replaced)").expect("an open picker is closed first");
    let set = open.find("self.pick = Some(").expect("the new picker is set");
    assert!(closed < set);
}

/// A capture that ends gives its frame up and disarms the deadline, and an answer carries the
/// capture it is for.
#[test]
fn a_capture_that_ends_gives_up_its_frame_and_its_deadline() {
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    let reset = function_body(&app, "fn capture_reset(");
    assert!(reset.contains("pending.cancel()") && reset.contains("due = None") && reset.contains("capture_timer_sync"));
    assert!(function_body(&app, "fn capture_finish(").contains("capture_reset()"), "every ending resets");
    let frame = function_body(&app, "fn capture_frame(");
    assert!(frame.contains("generation != self.capture.flow.generation()"), "a late frame is told by its generation");
    let screencopy = production_code_without_comments(&captures_file("features/captures/screencopy.rs"));
    assert!(function_body(&screencopy, "pub fn cancel(self)").contains(".destroy()"), "the frame object is destroyed");
}

/// The frame's deadline is armed only while a frame is awaited: it is set in one place, right
/// after the frame was asked, and its expiry goes through the flow (`grab_expired`, which ignores
/// a capture that no longer waits) and gives the asked frame up.
#[test]
fn the_frame_deadline_is_armed_only_while_a_frame_is_awaited() {
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert_eq!(app.matches("due = Some(").count(), 1, "one place arms the deadline");
    let grab = function_body(&app, "fn capture_grab(");
    let asked = grab.find("Some(pending) =>").expect("the frame was asked");
    assert!(grab[asked..].contains("due = Some(Instant::now() + GRAB_LIMIT)"), "armed only once a frame request exists");
    let frame = function_body(&app, "fn capture_frame(");
    assert!(frame.contains("due = None"), "an answer disarms it");
    let tick = function_body(&app, "fn capture_tick(");
    assert!(tick.contains("flow.grab_expired(") && tick.contains("pending.cancel()") && tick.contains("due = None"));
}

/// alpheus signals only the external program it started itself: the recorder's stop and the
/// shutdown go through `Watched::interrupt` (the program's own process group, by the pid alpheus is
/// still the parent of), in `record/mod.rs` only. No capture or wallpaper file sends a signal of its own,
/// names a process by a pattern or reads another process; only the tools, the recorder and the control center's managed terminal, started free in
/// `center/run.rs` (`center_signals_only_the_terminal_it_started`), start one: the owner's go, 2026-11-27 and 2026-12-01.
/// The voice feature joins by the spec the owner approved on 2026-12-15: dictation's recorder, interrupted once
/// (`features/voice/app/dictate/mod.rs`), and its children started watched there and in `read.rs`.
#[test]
fn the_recording_signal_reaches_only_the_recorder_alpheus_started() {
    for (p, t) in source_files() {
        let name = relative_path(&p);
        let code = production_code_without_comments(&t);
        if code.contains(".interrupt()") {
            assert!(
                ["features/captures/record/mod.rs", "features/voice/app/dictate/mod.rs"].contains(&name.as_str()),
                "a watched child interrupted outside a recorder"
            );
        }
        // The free start (no signal at its launcher's end): the power off command's and the managed
        // control-center window's; this crate's executor wrapper only forwards it.
        if code.contains("spawn_watched_free(") {
            assert!(
                ["features/timer/steps.rs", "features/center/run.rs", "nonblocking.rs"].contains(&name.as_str()),
                "a free watched child in {name}"
            );
        }
        if code.contains("spawn_watched(") {
            // `features/launcher/files/show/mod.rs`: Open folder's `gdbus`, pinned to that one call by
            // `open_folder_watches_only_gdbus` (guardrails_launcher.rs); the owner's go, 2026-12-16.
            assert!(
                [
                    "features/captures/tools/mod.rs",
                    "features/captures/record/mod.rs",
                    "nonblocking.rs",
                    "features/voice/app/dictate/mod.rs",
                    "features/voice/app/read/mod.rs",
                    "features/launcher/files/show/mod.rs"
                ]
                .contains(&name.as_str()),
                "a watched child in {name}"
            );
        }
        // A fed engine: the reading's, and this crate's executor wrapper that only forwards it.
        if code.contains("spawn_fed(") {
            assert!(["nonblocking.rs", "features/voice/app/read/mod.rs"].contains(&name.as_str()), "a fed child in {name}");
        }
        if code.contains("spawn_watched_with_input(") {
            assert!(
                ["nonblocking.rs", "features/voice/app/dictate/mod.rs", "features/voice/app/read/mod.rs"].contains(&name.as_str()),
                "a watched child with input in {name}"
            );
        }
        if name.starts_with("features/captures/") || name.starts_with("features/wallpaper/") || name == "features/wallpaper/mod.rs" {
            for p in ["kill(", "SIGINT", "SIGTERM", "SIGKILL", "pkill", "killall", "pgrep", "pidof", "/proc/"] {
                assert!(!code.contains(p), "{p} in {name}");
            }
        }
    }
    let record = production_code_without_comments(&captures_file("features/captures/record/mod.rs"));
    assert_eq!(record.matches(".interrupt()").count(), 2, "the stop and the shutdown");
    let dictate = production_code_without_comments(&captures_file("features/voice/app/dictate/mod.rs"));
    assert_eq!(dictate.matches(".interrupt()").count(), 1, "the dictation's stop of its own recorder");
    assert!(function_body(&record, "pub fn stop(").contains("self.child.interrupt()"));
    let end = function_body(&record, "pub fn end_at_shutdown(");
    let interrupt = end.find("self.child.interrupt()").expect("the shutdown interrupts the recorder");
    let wait = end.find("self.child.wait_exit(limit)").expect("then waits for it, at most the limit");
    assert!(interrupt < wait);
    // Past the limit the interrupted recorder is let go, never dropped (a drop kills its group).
    assert!(end[wait..].contains("self.child.release()"), "a recorder still finishing its file is never killed");
}
