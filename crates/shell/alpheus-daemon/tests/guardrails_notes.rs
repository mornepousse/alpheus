//! The notepad's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, log_calls, panicking_index, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, listed};

/// The text of one production file, by its path under `src/` or, for a file of the pad's crate, by
/// its name there (`alpheus-notes/tabs/list.rs`).
fn file(name: &str) -> String {
    let found = files::daemon_files().into_iter().find(|(p, _)| files::daemon_path(p) == name);
    found.unwrap_or_else(|| panic!("{name}")).1
}

/// Quick notes: a click that ticks a box is an edit like a typed one: it starts the save's clock and
/// syncs the timer. No fake seat exists to press the pointer, so this reads the source.
#[test]
fn a_notes_click_starts_the_save_clock() {
    let prod = production_code_without_comments(&file("features/notes/surface.rs"));
    let body = function_body(&prod, "pub(crate) fn notes_pointer(");
    let click = body.find("text_click(").expect("a left press clicks the text (`text_click`, then the model)");
    let after = &body[click..];
    let stamp = after.find("stamp_dirty()").expect("a click stamps the save clock");
    let sync = after.find("notes.sync_timer(").expect("a click syncs the save timer");
    assert!(stamp < sync, "the clock is stamped before the timer is synced");
    // A press on the title row is a tab's click, asked before the text's (in the press: a drag's
    // motion asks the text cells too, earlier in the function).
    let press = &body[body.find("PointerEventKind::Press").expect("the pointer handles a press")..];
    let tab = press.find("view::tab_hit(").expect("a left press on the title row asks the tab row");
    assert!(tab < press.find("view::hit(").expect("a left press asks the text cells"), "the tab row is asked before the text");
}

/// Every `.rs` file under `src/` (and of `alpheus-base`, named `alpheus-base/<path>`), `tests.rs` included: for the scans of raw
/// text, which must also see test code (no real call, no forbidden word).
fn all_source_files() -> Vec<(PathBuf, String)> {
    files::daemon_files()
}

/// The production files: `all_source_files()` without the `tests.rs` files
/// (the moved-out `#[cfg(test)] mod tests;` bodies).
fn source_files() -> Vec<(PathBuf, String)> {
    all_source_files().into_iter().filter(|(p, _)| !files::is_test_file(p)).collect()
}

/// Path of `p` relative to `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) (e.g. `sources/hypr.rs`, or
/// `sources/hypr/mod.rs` if `sources::hypr` ever becomes a directory):
/// unlike the last two path components, this form stays correct no matter
/// how deeply nested — a plain `components().rev().take(2)` would lose the
/// `sources/` prefix as soon as a module gained a subdirectory.
fn relative_path(p: &Path) -> String {
    files::daemon_path(p)
}

/// Quick notes: the pad's pure files (the crate `alpheus-notes`, keep.rs and switch aside, and the daemon's `mod.rs`) run on each key and must never panic, slice a string by range
/// (a boundary panic's message embeds the text) nor log (the note is private). Production code only.
const NOTES_PURE: [&str; 48] = [
    "alpheus-notes/lib.rs",
    "alpheus-notes/text/mod.rs",
    "alpheus-notes/text/pad.rs",
    "alpheus-notes/text/fit.rs",
    "alpheus-notes/text/clean.rs",
    "alpheus-notes/text/lines.rs",
    "alpheus-notes/text/lists.rs",
    "alpheus-notes/text/math.rs",
    "alpheus-notes/text/spans.rs",
    "alpheus-notes/text/summary.rs",
    "alpheus-notes/edit/mod.rs",
    "alpheus-notes/edit/keys.rs",
    "alpheus-notes/edit/motion.rs",
    "alpheus-notes/edit/notes/mod.rs",
    "alpheus-notes/edit/notes/boxes.rs",
    "alpheus-notes/edit/notes/clipboard.rs",
    "alpheus-notes/edit/notes/find.rs",
    "alpheus-notes/edit/notes/fold.rs",
    "alpheus-notes/edit/notes/lines_edit.rs",
    "alpheus-notes/edit/notes/modes.rs",
    "alpheus-notes/edit/notes/moves.rs",
    "alpheus-notes/edit/notes_outcome.rs",
    "alpheus-notes/edit/palette.rs",
    "alpheus-notes/edit/refusal.rs",
    "alpheus-notes/edit/sidebar.rs",
    "alpheus-notes/edit/undo.rs",
    "alpheus-notes/draw/mod.rs",
    "alpheus-notes/draw/palette.rs",
    "alpheus-notes/draw/sidebar.rs",
    "alpheus-notes/draw/view.rs",
    "alpheus-notes/disk/mod.rs",
    "alpheus-notes/disk/append.rs",
    "alpheus-notes/disk/store.rs",
    "alpheus-notes/disk/fingerprint.rs",
    "alpheus-notes/disk/moved.rs",
    "features/notes/mod.rs",
    "alpheus-notes/text/marks.rs",
    "alpheus-notes/text/box_at.rs",
    "alpheus-notes/tabs/mod.rs",
    "alpheus-notes/tabs/files.rs",
    "alpheus-notes/tabs/list.rs",
    "alpheus-notes/tabs/messages.rs",
    "alpheus-notes/tabs/name.rs",
    "alpheus-notes/tabs/tab.rs",
    "alpheus-notes/tabs/tab_move.rs",
    "alpheus-notes/draw/look.rs",
    "alpheus-notes/draw/row.rs",
    "alpheus-notes/draw/span.rs",
];

/// 1 when `text.rs`'s only `replace_range` is the one in `fn splice`, after both ends are checked
/// with `is_char_boundary`; else 0 (so the count check fails). The body is read from the code alone,
/// so a comment naming either check cannot grant the exemption.
fn checked_replace_range(text: &str) -> usize {
    let code = production_code_without_comments(text);
    let splice = function_body(&code, "fn splice(");
    let call = splice.find(".replace_range(");
    let checks = splice.find("is_char_boundary(range.start)").zip(splice.find("is_char_boundary(range.end)"));
    match (call, checks) {
        (Some(call), Some((a, b))) if a < call && b < call => 1,
        _ => 0,
    }
}

#[test]
fn the_notes_pure_parts_have_no_panicking_path_and_log_nothing() {
    let glue = "the pad's glue: it logs fixed words and spawns the copy command, the_notes_glue_has_no_panicking_path reads it";
    assert_listed(
        &NOTES_PURE,
        "features/notes",
        &[
            ("features/notes/app.rs", glue),
            ("alpheus-notes/disk/keep.rs", glue),
            ("features/notes/paste.rs", glue),
            ("features/notes/surface.rs", glue),
            ("alpheus-notes/disk/switch.rs", glue),
        ],
    );
    let files = source_files();
    for name in NOTES_PURE {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in ["log(", "log::write", "alpheus_base::log"] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for code in production_code_without_comments(t).lines() {
            if let Some(why) = panicking_index(code) {
                panic!("{why} in {name}'s production code");
            }
        }
        // The `String` methods that panic off a scalar boundary (M2). One exemption: `Pad::splice`'s
        // `replace_range`, after it checked both ends with `is_char_boundary`.
        for p in [".replace_range(", ".split_at(", ".truncate(", ".split_off("] {
            let allowed = if name == "alpheus-notes/text/pad.rs" && p == ".replace_range(" { checked_replace_range(t) } else { 0 };
            assert_eq!(production.matches(p).count(), allowed, "{p} in {name}'s production code");
        }
    }
}

/// Quick notes: the notes file is written only through `state_file` (atomic, private, never a
/// followed link), and only `store/mod.rs` calls its writers.
#[test]
fn notes_files_are_written_only_through_state_file() {
    let mut seen = 0;
    for (p, t) in source_files() {
        let name = relative_path(&p);
        if !(name.starts_with("features/notes/") || name.starts_with("alpheus-notes/")) {
            continue;
        }
        seen += 1;
        let production = production_code(&t);
        for never in ["File::create", "OpenOptions", "fs::write", "fs::rename", "remove_file", "hard_link", "renameat"] {
            assert!(!production.contains(never), "{never} in {name}");
        }
        if name != "alpheus-notes/disk/store.rs" {
            for only_store in ["write_private", "remove_private", "rename_private", "rename_over_private"] {
                assert!(!production.contains(only_store), "{only_store} in {name}");
            }
        }
    }
    assert!(seen >= 7, "the notes files were found: {seen}");
}

/// Quick notes: every tab's file name comes from `tabs.rs`; no other file spells one, and no
/// `format!` builds one.
#[test]
fn the_notes_file_names_come_from_tabs_only() {
    let mut seen = 0;
    for (p, t) in source_files() {
        let name = relative_path(&p);
        if !(name.starts_with("features/notes/") || name.starts_with("alpheus-notes/")) || name == "alpheus-notes/tabs/files.rs" {
            continue;
        }
        seen += 1;
        let code = production_code_without_comments(&t);
        for spelled in [".txt\"", "\"notes-"] {
            assert!(!code.contains(spelled), "{spelled} in {name}: a notes file name comes from tabs.rs");
        }
        for call in code.split("format!(").skip(1) {
            let call = call.split(';').next().unwrap_or_default();
            assert!(!call.contains("notes-") && !call.contains(".txt"), "a notes path is built by format! in {name}");
        }
    }
    assert!(seen >= 7, "the notes files were found: {seen}");
}

/// Quick notes: nothing of the pad outlives it. `notes_close` takes the pad out before it syncs the
/// timer (so it disarms) and releases the keyboard (wanted while the pad is `Some`); the save timer's
/// callback marks it fired before anything else.
#[test]
fn the_notes_timer_and_pipe_live_only_while_open() {
    let files = source_files();
    let app = &files.iter().find(|(p, _)| relative_path(p) == "features/notes/app.rs").expect("features/notes/app.rs").1;
    let prod = production_code_without_comments(app);
    let close = function_body(&prod, "pub(crate) fn notes_close(");
    let take = close.find("self.notes.open.take()").expect("notes_close takes the pad out");
    let at = close.find("notes.sync_timer(").unwrap_or_else(|| panic!("notes_close syncs the timer: {close}"));
    assert!(take < at, "notes_close must take the pad before the timer syncs: {close}");
    let fire = function_body(&prod, "fn notes_save_fire(");
    let first = fire.trim_start_matches('{').trim_start();
    assert!(first.starts_with("app.notes.timer.fired()"), "notes_save_fire marks the timer fired first: {fire}");
}

/// Quick notes: the pad's glue never logs the note: no `log(` line names its text, its selection
/// or its buffer. The code alone, so a commented example of a line that would leak is not read as
/// one.
#[test]
fn the_notes_glue_never_logs_the_text() {
    let files = source_files();
    for name in listed(
        "features/notes",
        &NOTES_PURE.map(|f| (f, "a pure file: NOTES_PURE reads it")),
        [
            "features/notes/surface.rs",
            "features/notes/app.rs",
            "alpheus-notes/disk/keep.rs",
            "features/notes/paste.rs",
            "alpheus-notes/disk/switch.rs",
        ],
    ) {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        let prod = production_code_without_comments(t);
        for call in log_calls(&prod) {
            // A close reason's log word (`CloseReason::text`) is the one `text` allowed.
            let call = call.replace("reason.text()", "reason");
            for word in ["text", "selected", "pad.text", "model.pad", ".name", "name_of(", "first_bytes(", "tabs.list", "Tab {"] {
                assert!(!call.contains(word), "a log call in {name} names `{word}`: {call}");
            }
        }
    }
}

/// Quick notes: the pad runs one command, the copy program, with the selection on its standard
/// input; nothing else is started from `src/features/notes/`.
#[test]
fn the_notes_spawn_only_the_copy_command() {
    let mut seen = 0;
    for (p, t) in source_files() {
        let name = relative_path(&p);
        if !(name.starts_with("features/notes/") || name.starts_with("alpheus-notes/")) {
            continue;
        }
        seen += 1;
        // The forbidden calls are a word list: the comments stay, so the token appears in neither.
        let with_comments = production_code(&t);
        for never in [".spawn(", ".spawn_argv(", ".capture(", ".stream(", ".run(", ".run_silent("] {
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

/// The pad's glue never panics on its own either: no panicking index here (a boundary panic's
/// message embeds the text, and the panic hook logs it), and clippy denies unwrap, expect and panic.
#[test]
fn the_notes_glue_has_no_panicking_path() {
    let files = source_files();
    for name in listed(
        "features/notes",
        &NOTES_PURE.map(|f| (f, "a pure file: NOTES_PURE reads it")),
        [
            "features/notes/surface.rs",
            "features/notes/app.rs",
            "alpheus-notes/disk/keep.rs",
            "features/notes/paste.rs",
            "alpheus-notes/disk/switch.rs",
        ],
    ) {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        for code in production_code_without_comments(t).lines() {
            if let Some(why) = panicking_index(code) {
                panic!("{why} in {name}'s production code");
            }
        }
    }
}

/// Quick notes: nine tabs at most, nine files named in one place.
#[test]
fn the_notes_hold_at_most_nine_tabs() {
    let prod = production_code_without_comments(&file("alpheus-notes/tabs/files.rs"));
    assert!(prod.contains("MAX_TABS: usize = 9;"), "nine tabs");
    let at = prod.find("const FILES: [&str; MAX_TABS] =").expect("the FILES array");
    let after = &prod[at..];
    let files = after.get(after.find("] =").unwrap_or_default() + 3..).and_then(|rest| rest.split("];").next()).unwrap_or_default();
    let entries = files.trim().trim_start_matches('[').split(',').filter(|e| !e.trim().is_empty()).count();
    assert_eq!(entries, 9, "the FILES array holds nine entries: {files}");
}

/// Quick notes: the pad's box follows the launcher's rule: its scrims are created before it, under
/// their own namespace, so it stacks above them.
#[test]
fn the_notes_scrims_are_created_before_the_box() {
    let prod = production_code_without_comments(&file("features/notes/surface.rs"));
    let body = function_body(&prod, "pub(super) fn notes_open(");
    let scrims_at = body.find("self.notes_scrims(qh)").expect("the scrims are created in notes_open");
    let box_at = body.find("Layer::Overlay, Some(NAMESPACE)").expect("the box's layer surface is created in notes_open");
    assert!(scrims_at < box_at, "the pad's scrims must be created before its box, so it stacks above them");
    assert!(prod.contains("const SCRIM_NAMESPACE: &str = \"alpheus-notes-scrim\";"), "the pad's scrims are alpheus-notes-scrim");
}

/// Quick notes: the tab list is not resident: `NotesApp` holds only the pad, its timer and the kept text,
/// the kept text its tab's number, and `Tabs` is named only by the files that build or draw the list.
#[test]
fn nothing_of_the_tabs_is_resident_while_closed() {
    let app = production_code_without_comments(&file("features/notes/app.rs"))
        + &production_code_without_comments(&file("alpheus-notes/disk/keep.rs"));
    let fields = |name: &str| -> Vec<String> {
        let at = app.find(name).unwrap_or_else(|| panic!("{name}"));
        let body = &app[at..];
        let body = &body[body.find('{').unwrap_or_default() + 1..];
        let body = body.split('}').next().unwrap_or_default();
        body.split(',')
            .filter_map(|f| f.split(':').next().map(|n| n.replace("pub(super)", "").replace("pub ", "").trim().to_string()))
            .filter(|n| !n.is_empty())
            .collect()
    };
    assert_eq!(fields("struct NotesApp"), ["open", "timer", "unsaved"]);
    assert_eq!(fields("struct Kept"), ["text", "seen", "number"]);
    for (p, t) in source_files() {
        let name = relative_path(&p);
        let allowed = [
            "alpheus-notes/tabs/list.rs",
            "alpheus-notes/draw/row.rs",
            "alpheus-notes/disk/switch.rs",
            "features/notes/surface.rs",
            "alpheus-notes/draw/view.rs",
        ]
        .map(str::to_string);
        if (name.starts_with("features/notes/") || name.starts_with("alpheus-notes/")) && !allowed.contains(&name) {
            let code = production_code_without_comments(&t);
            // The type, not `NotesOutcome::Tabs` (the tab key's outcome).
            for held in ["tabs::Tabs", "Tabs::", ": Tabs", "&Tabs", "&mut Tabs", "<Tabs"] {
                assert!(!code.contains(held), "`{held}` in {name}");
            }
        }
    }
}

/// Quick notes: a tab switch saves the tab it leaves before it loads the next.
#[test]
fn a_tab_switch_saves_before_it_loads() {
    let prod = production_code_without_comments(&file("alpheus-notes/disk/switch.rs"));
    let switch = function_body(&prod, "fn switch_to(");
    let leave = switch.find("leave(").expect("switch_to leaves the tab");
    let enter = switch.find("enter(").expect("switch_to enters the next");
    assert!(leave < enter, "a switch saves (leave) before it loads (enter): {switch}");
    assert!(function_body(&prod, "fn leave(").contains("store::save("), "leave saves");
    assert!(function_body(&prod, "fn enter(").contains("store::load("), "enter loads");
}

/// Quick notes: a key the pad does not map (F5, Ctrl+Z, Alt+a) answers the close question `no`; a
/// modifier alone does not (it is half of a chord). No fake seat exists, so this reads the source.
#[test]
fn an_unmapped_key_cancels_the_close_question() {
    let prod = production_code_without_comments(&file("features/notes/app.rs"));
    let body = function_body(&prod, "pub(crate) fn key(");
    let translate = body.find("keys::translate(").expect("the leaf's key translates the key");
    let modifier = body.find("is_modifier_key()").expect("a modifier alone is not an answer");
    let cancel = body.find("cancel_confirm()").expect("an unmapped key cancels the question");
    assert!(translate < modifier && modifier < cancel, "translate, then the modifier check, then the cancel: {body}");
}
