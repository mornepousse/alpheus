//! The captures' guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, log_calls, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::{files_under, listed};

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
    // The leaf drops the picker and says its answer; the root's mapper gives the pages back, then tells the capture.
    let closed = function_body(&pick, "fn closed(");
    assert!(closed.contains("drop(self)"), "the picker, its frame with it, is dropped");
    let outs = production_code_without_comments(&captures_file("startup/route/outs.rs"));
    let mapped = function_body(&outs, "pub(crate) fn map_pick(");
    let closed_arm = mapped.find("PickOut::Closed").expect("a close is mapped");
    let released = mapped[closed_arm..].find("release_memory()").expect("the pages are given back");
    let answered = mapped[closed_arm..].find("capture_picked(").expect("the capture is told");
    assert!(released < answered, "given back, then answered");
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
/// and a picker opened over another has the old one closed first, by the host (its answer is the old capture's,
/// which the flow ignores).
#[test]
fn a_picker_never_outlives_its_capture() {
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert!(function_body(&app, "fn capture_reset(").contains("self.pick.discard()"), "the reset drops the picker");
    let pick = production_code_without_comments(&captures_file("features/captures/pick_app/mod.rs"));
    // The leaf's discard says `Dropped`, the mapper gives the pages back: neither reaches the flow.
    let outs = production_code_without_comments(&captures_file("startup/route/outs.rs"));
    let mapped = function_body(&outs, "pub(crate) fn map_pick(");
    let dropped = &mapped[mapped.find("PickOut::Dropped").expect("a discard is mapped")..];
    assert!(dropped.contains("release_memory()"), "{dropped}");
    for (name, discard) in [("the mapper", dropped), ("the leaf", function_body(&pick, "fn discarded("))] {
        for p in ["capture_picked", "capture_guarded", "flow"] {
            assert!(!discard.contains(p), "{name}'s discard reaches {p}: the reset would re-enter the flow");
        }
    }
    let open = function_body(&pick, "pub(crate) fn pick_open(");
    // The host closes an open picker (every overlay shown, itself included) before it answers the ask.
    let asked = open.find("self.ask_open_now(OpenAsk::Overlay(OverlayKind::Pick))").expect("an open picker is closed first, by the host");
    let set = open.find("self.pick.set(").expect("the new picker is set");
    assert!(asked < set);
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

/// The selector's surface logs fixed words only: never the rectangle, an output's name or a key.
/// The two variable parts are a close reason's word and the guard's `what`, themselves fixed.
fn selector_unfixed_log(code: &str) -> Option<String> {
    for call in log_calls(code) {
        let mut text = call.to_string();
        // The one placeholder filled by a variable: the close reason's word.
        if text.contains(", reason.text()") {
            text = text.replace(", reason.text()", "").replacen("{}", "", 1);
        }
        text = text.replace("{what}", "");
        let arg = call["log(".len()..call.len().saturating_sub(1)].trim();
        let arg = arg.strip_prefix("&format!(").and_then(|a| a.strip_suffix(')')).unwrap_or(arg).trim();
        if !arg.starts_with('"') || text.contains('{') {
            return Some(call.to_string());
        }
    }
    None
}

#[test]
fn the_selector_logs_fixed_words_only() {
    let files = source_files();
    let t = &files.iter().find(|(p, _)| relative_path(p) == "features/captures/select_app/mod.rs").expect("select_app.rs").1;
    let code = production_code_without_comments(t);
    assert_eq!(selector_unfixed_log(&code), None);
    assert!(code.matches("log(").count() >= 6, "the log calls were found");
    for p in [".expect(", ".unwrap()", "panic!("] {
        assert!(!production_code(t).contains(p), "{p} in features/captures/select_app.rs's production code");
    }
}

#[test]
fn the_selector_log_guardrail_helper_bites() {
    assert_eq!(selector_unfixed_log("log(\"capture: selector shown\");"), None);
    assert_eq!(selector_unfixed_log("log(&format!(\"capture: selector closed ({})\", reason.text()));"), None);
    assert_eq!(selector_unfixed_log("log(&format!(\"capture error in {what}\"));"), None);
    assert!(selector_unfixed_log("log(&format!(\"capture: area {rect:?}\"));").is_some(), "a geometry");
    assert!(selector_unfixed_log("log(&format!(\"capture: area {}x{}\", r.width, r.height));").is_some(), "a bare placeholder");
    assert!(selector_unfixed_log("log(&label);").is_some(), "a variable");
}

/// The capture glue logs fixed words only: never a path, a file name, a geometry or an output name
/// (the notice carries the file's name, the log never does).
#[test]
fn the_capture_logs_fixed_words_only() {
    for name in listed(
        "features/captures",
        &[],
        [
            "features/captures/app.rs",
            "features/captures/deliver/mod.rs",
            "features/captures/mod.rs",
            "features/captures/paths/mod.rs",
            "features/captures/tools/mod.rs",
            "features/captures/record/mod.rs",
            "features/captures/encode.rs",
            "features/captures/lost.rs",
            "features/captures/pick/mod.rs",
            "features/captures/pick_app/mod.rs",
            "features/captures/screencopy.rs",
            "features/captures/select/mod.rs",
            "features/captures/select_app/mod.rs",
            "features/captures/select_app/open_select.rs",
            "features/captures/select_app/select_surface.rs",
            "features/captures/pick_app/pick_surface.rs",
        ],
    ) {
        let t = captures_file(name);
        let code = production_code_without_comments(&t);
        assert_eq!(selector_unfixed_log(&code), None, "{name}");
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production_code(&t).contains(p), "{p} in {name}'s production code");
        }
    }
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert!(app.matches("log(").count() >= 10, "the log calls were found");
    // The worker, the protocol, the encoder and the pure files never log at all: the glue says one
    // word per ending, and a frame or a buffer never reaches a log line.
    let logs = "it logs fixed words, the_capture_logs_fixed_words_only reads it";
    for name in listed(
        "features/captures",
        &[
            ("features/captures/app.rs", logs),
            ("features/captures/pick_app/mod.rs", logs),
            ("features/captures/select_app/mod.rs", logs),
            ("features/captures/select_app/open_select.rs", logs),
        ],
        [
            "features/captures/deliver/mod.rs",
            "features/captures/mod.rs",
            "features/captures/paths/mod.rs",
            "features/captures/screencopy.rs",
            "features/captures/encode.rs",
            "features/captures/lost.rs",
            "features/captures/pick/mod.rs",
            "features/captures/tools/mod.rs",
            "features/captures/record/mod.rs",
            "features/captures/select/mod.rs",
            "features/captures/select_app/select_surface.rs",
            "features/captures/pick_app/pick_surface.rs",
        ],
    ) {
        let code = production_code_without_comments(&captures_file(name));
        for p in ["log(", "log::", "eprintln!", "println!", "eprint!", "dbg!("] {
            assert!(!code.contains(p), "{p} in {name}");
        }
    }
}

/// The flow and the paths are pure: no clock, no environment, no file, no thread.
#[test]
fn the_capture_flow_and_paths_are_pure() {
    for name in listed(
        "features/captures",
        &[
            ("features/captures/app.rs", "the glue: it owns the clock, the environment and the worker thread"),
            ("features/captures/deliver/mod.rs", "the worker's delivery: it saves the file"),
            ("features/captures/record/mod.rs", "the recorder: it reads the file the recording leaves"),
            ("features/captures/tools/mod.rs", "the external tools: they are judged by the files they leave"),
        ],
        [
            "features/captures/mod.rs",
            "features/captures/paths/mod.rs",
            "features/captures/encode.rs",
            "features/captures/lost.rs",
            "features/captures/pick/mod.rs",
            "features/captures/pick_app/mod.rs",
            "features/captures/screencopy.rs",
            "features/captures/select/mod.rs",
            "features/captures/select_app/mod.rs",
            "features/captures/select_app/open_select.rs",
            "features/captures/select_app/select_surface.rs",
            "features/captures/pick_app/pick_surface.rs",
        ],
    ) {
        let code = production_code_without_comments(&captures_file(name));
        for p in ["Instant", "SystemTime", "std::env", "std::fs", "File::", "thread::", "Command"] {
            assert!(!code.contains(p), "{p} in {name}'s production code");
        }
    }
}

/// The picker's surface logs fixed words only: never a colour, a position, an output's name or a
/// key. The two variable parts are a close reason's word and the guard's `what`, themselves fixed.
#[test]
fn the_picker_logs_fixed_words_only() {
    let t = captures_file("features/captures/pick_app/mod.rs");
    let code = production_code_without_comments(&t);
    assert_eq!(selector_unfixed_log(&code), None);
    assert!(code.matches("log(").count() >= 5, "the log calls were found");
    for p in [".expect(", ".unwrap()", "panic!("] {
        assert!(!production_code(&t).contains(p), "{p} in features/captures/pick_app.rs's production code");
    }
    // The value's text is the notice's, never a log's: the glue's ending word is fixed.
    let app = production_code_without_comments(&captures_file("features/captures/app.rs"));
    assert!(app.contains("Finish::Picked(_) => log(\"capture: colour copied\")"));
}
