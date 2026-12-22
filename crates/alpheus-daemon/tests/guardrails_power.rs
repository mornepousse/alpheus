//! The power countdowns' guardrails that read the daemon's sources, apart from `guardrails.rs`,
//! which sits at its ceiling; the scanners are the same (`support/code.rs`). There are two
//! countdowns: the ⏻ menu's (`features/power/mod.rs`) and the quick panel's session row
//! (`features/quick/{mod,keys}.rs`); each lives and dies with its own popup.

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

/// The power menu's countdown lives and dies with the menu: it is a field of the menu's `Power`
/// (dropped whole with its popup) and of nothing else, `power_closed` disarms the timer whatever
/// closed the menu, and `power_tick` syncs the timer again after every tick, so the countdown's
/// one-second timer exists only while a countdown runs. No field of `App` holds a countdown, and
/// no file but `power/mod.rs` builds or stores one (the panel's own is the next test).
#[test]
fn power_countdown_closed_popup_disarms_the_timer() {
    let files = source_files();
    let src = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    let (power_mod, power_app, wayland) = (src("features/power/mod.rs"), src("features/power/app.rs"), src("wayland/mod.rs"));
    let closed = function_body(&power_app, "pub(crate) fn power_closed(");
    assert!(closed.contains("self.power.closed(self.loop_handle.as_ref(), App::power_tick)"), "{closed}");
    let power_object = src("features/power/power_app.rs");
    let object = function_body(&power_object, "pub(crate) fn closed<D: 'static>(");
    assert!(object.contains("self.timer.sync_opt(handle, None, fire)"), "the menu's end removes the timer: {object}");
    let tick = function_body(&power_app, "pub(crate) fn power_tick(");
    let (due, sync) = (tick.find(".due("), tick.rfind("app.power_timer_sync()"));
    assert!(matches!((due, sync), (Some(d), Some(s)) if d < s), "the timer re-synced after every tick: {tick}");
    let sync = function_body(&power_app, "pub(crate) fn power_timer_sync(");
    assert!(sync.contains("self.power.deadline()"), "the menu's own deadline: {sync}");
    let deadline = function_body(&power_object, "pub(crate) fn deadline(");
    assert!(deadline.contains("self.menu.as_ref().and_then(Power::deadline)"), "no menu, no deadline: {deadline}");
    let app = function_body(&wayland, "pub struct App {");
    for word in ["Countdown", "counting"] {
        assert!(!app.contains(word), "a field of App holds {word}: the countdown belongs to the menu");
    }
    let power = function_body(&power_mod, "pub struct Power {");
    assert!(power.contains("pub counting: Option<Countdown>,"), "{power}");
    for (path, text) in &files {
        let name = relative_path(path);
        if name == "features/power/mod.rs" {
            continue;
        }
        let code = production_code_without_comments(text);
        for form in ["Countdown { entry", "Option<Countdown>", "power::Countdown", ".counting =", "counting: Some"] {
            assert!(!code.contains(form), "{form} in {name}: only the menu's model holds the menu's countdown");
        }
        assert!(!code.lines().any(|l| l.contains("power::") && l.contains("Countdown")), "{name} imports the menu's countdown");
    }
}

/// The quick panel's countdown (`Counting`, held in `Quick::ticking`) lives and dies with the panel:
/// its type is named in `features/quick/mod.rs` and `features/quick/keys.rs` only, its field is read
/// and written there only (the drawing and the wiring go through `Quick::counting`), `App` holds
/// neither, and the wiring logs its start and cancel with the menu's own fixed lines
/// (`countdown_log`) around every call that can change it.
#[test]
fn the_panels_countdown_lives_in_the_quick_files_only() {
    let files = source_files();
    let src = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    let wayland = src("wayland/mod.rs");
    let app = function_body(&wayland, "pub struct App {");
    for word in ["Counting", "ticking"] {
        assert!(!app.contains(word), "a field of App holds {word}: the panel's countdown belongs to the panel");
    }
    let quick_mod = src("features/quick/mod.rs");
    let quick = function_body(&quick_mod, "pub struct Quick {");
    assert!(quick.contains("pub ticking: Option<keys::Counting>,"), "{quick}");
    for (path, text) in &files {
        let name = relative_path(path);
        if matches!(name.as_str(), "features/quick/mod.rs" | "features/quick/keys.rs")
            || name.ends_with("tests.rs")
            || name.split('/').any(|c| c == "tests")
        {
            continue;
        }
        let code = production_code_without_comments(text);
        for word in ["Counting", "ticking"] {
            assert!(!code.contains(word), "{word} in {name}: only features/quick/{{mod,keys}}.rs hold the panel's countdown");
        }
    }
    let wiring = src("features/quick/app/mod.rs");
    let with = function_body(&wiring, "pub(crate) fn quick_with(");
    let refresh = function_body(&wiring, "pub(crate) fn quick_refresh(");
    for (name, body) in [("quick_with", &with), ("quick_refresh", &refresh)] {
        assert!(
            body.contains("counting_entry(q)") && body.contains("log_countdown(before, q)"),
            "{name} logs the countdown's changes: {body}"
        );
    }
    let log = function_body(&wiring, "fn log_countdown(");
    assert!(log.contains("countdown_log(") && log.contains("PowerAction::Nothing"), "the menu's fixed lines: {log}");
}

/// The panel's session rows (`RunAndClose`) start through the scoped spawn, not the bare one: the
/// locker lives as long as the lock and must survive a restart of the daemon's control group. One
/// body (`spawn::start`) serves both ways; the panel's other commands stay bare.
#[test]
fn the_quick_panels_run_and_close_spawns_in_its_own_scope() {
    let files = source_files();
    let src = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    let (quick, spawn, power) = (src("features/quick/app/mod.rs"), src("features/quick/spawn.rs"), src("features/power/app.rs"));
    let action = function_body(&quick, "pub(crate) fn quick_action(");
    let arm = &action[action.find("QuickAction::RunAndClose").expect("the arm")..];
    let arm = &arm[..arm.find("close_popup").expect("closes after")];
    assert!(arm.contains("start(self, How::Scoped,"), "{arm}");
    assert!(!arm.contains("quick_spawn("), "{arm}");
    let bare = function_body(&quick, "pub(crate) fn quick_spawn(");
    assert!(bare.contains("start(self, How::Bare,"), "the other commands stay bare: {bare}");
    let start = function_body(&spawn, "pub(crate) fn start(");
    // Each arm holds its own call: swapped arms would scope the bare commands and bare the locker.
    let arm_of = |from: &str| {
        let at = start.find(from).unwrap_or_else(|| panic!("{from}: {start}")) + from.len();
        let rest = &start[at..];
        rest[..rest.find("How::").or_else(|| rest.find("};")).unwrap_or(rest.len())].to_owned()
    };
    let (bare_arm, scoped_arm) = (arm_of("How::Bare =>"), arm_of("How::Scoped =>"));
    assert!(scoped_arm.contains("spawn_logged_scoped(") && scoped_arm.contains("runtime_dir()"), "{scoped_arm}");
    assert!(bare_arm.contains("spawn_logged(") && !bare_arm.contains("_scoped"), "{bare_arm}");
    assert!(!power.contains("fn quick_spawn_scoped("), "no second copy of the panel's spawn");
    // The ⏻ menu's rows: a session command starts in its own scope, with the daemon's runtime directory.
    let row = function_body(&power, "fn power_spawn(");
    assert!(row.contains("spawn_session(") && row.contains("paths::runtime_dir()"), "{row}");
}
