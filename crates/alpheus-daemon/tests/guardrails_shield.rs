//! Shield mode's guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits at
//! its ceiling; the scanners are the same (`support/code.rs`).

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{call_texts, function_body, log_calls, panicking_index, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::listed;

/// The production files of `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) (the moved-out `tests.rs` bodies left out), as `guardrails.rs` reads them.
fn source_files() -> Vec<(PathBuf, String)> {
    let f = files::daemon_files();
    f.into_iter().filter(|(p, _)| !files::is_test_file(p)).collect()
}

/// Path of `p` relative to `src/` (and of `alpheus-base`, named `alpheus-base/<path>`).
fn relative_path(p: &Path) -> String {
    files::daemon_path(p)
}

/// The files of Shield mode whose guardrails read them all.
const SHIELD_FILES: [&str; 40] = [
    "alpheus-shield/auto/auto_shield.rs",
    "alpheus-shield/auto/headset/address.rs",
    "alpheus-shield/auto/headset/mod.rs",
    "alpheus-shield/auto/mod.rs",
    "alpheus-shield/auto/night/local_minute.rs",
    "alpheus-shield/auto/night/mod.rs",
    "alpheus-shield/auto/night/ramp.rs",
    "alpheus-shield/auto/night/sun.rs",
    "alpheus-shield/auto/night/window.rs",
    "alpheus-shield/auto/order.rs",
    "alpheus-shield/auto/power_acts.rs",
    "alpheus-shield/auto/power_saver.rs",
    "alpheus-shield/lib.rs",
    "alpheus-shield/shield/mod.rs",
    "alpheus-shield/shield/notice_kind.rs",
    "alpheus-shield/shield/run/job.rs",
    "alpheus-shield/shield/run/mod.rs",
    "alpheus-shield/shield/run/run_outcome.rs",
    "alpheus-shield/shield/run/shield_mail.rs",
    "alpheus-shield/shield/state/edge.rs",
    "alpheus-shield/shield/state/finish.rs",
    "alpheus-shield/shield/state/flag.rs",
    "alpheus-shield/shield/state/mod.rs",
    "alpheus-shield/shield/state/reason.rs",
    "alpheus-shield/shield/usb/line.rs",
    "alpheus-shield/shield/usb/mod.rs",
    "alpheus-shield/shield/verbs/allow.rs",
    "alpheus-shield/shield/verbs/devices_plan.rs",
    "alpheus-shield/shield/verbs/mod.rs",
    "alpheus-shield/shield/verbs/refusals.rs",
    "alpheus-shield/shield/verbs/status.rs",
    "alpheus-shield/shield/verbs/verb_ctx.rs",
    "alpheus-shield/shield/verbs/verb_plan.rs",
    "features/shield/mod.rs",
    "features/shield/app/mod.rs",
    "features/shield/app/leaf.rs",
    "features/shield/app/out.rs",
    "features/shield/app/step.rs",
    "alpheus-quick/details/shield/mod.rs",
    "alpheus-quick/details/shield/listing.rs",
];

/// A log line is one of the closed list's fixed words. No device name, id, `vid:pid`,
/// command, argument or path: what is left of each whole `log(` call once its literals are removed
/// names none of them, and every literal is one of the list's (a `<reason>` slot is filled by
/// `Reason::text` alone).
#[test]
fn the_shield_logs_name_nothing() {
    const CLOSED: [&str; 19] = [
        "shield: on",
        "shield: off",
        "shield: allow",
        "shield: now on",
        "shield: now off",
        "shield: switching {} failed ({})",
        "shield: allow failed ({})",
        "shield: listing failed ({})",
        "shield: more than 64 blocked devices; the rest not listed",
        "shield: the flag cannot be read",
        "shield: flag not watched ({})",
        "shield: flag not watched ({e})",
        "shield: flag not watched (shares the config directory's watch)",
        "shield: no notification (not serving)",
        "shield: worker failed",
        "shield: not started ({why})",
        "theme: mask not restored; watching again",
        "on",
        "off",
    ];
    const FORBIDDEN: [&str; 8] = ["name", "vid_pid", "id", "argv", "flag", "path", "config", "device"];
    let files = source_files();
    // The code alone, as in every other log guardrail of the repository: a commented example of a
    // line that would leak is not read as a log call.
    let src = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    // Every log call of the Shield's own files, and the Shield's lines of the others.
    let mut calls: Vec<(String, String)> = Vec::new();
    for name in listed("features/shield", &[], SHIELD_FILES) {
        calls.extend(log_calls(&src(name)).into_iter().map(|c| (name.to_string(), c.to_string())));
        // The worker's line goes through `alpheus_base::log::write(` rather than the `log` alias.
        calls.extend(call_texts(&src(name), &["log::write("]).into_iter().map(|c| (name.to_string(), c)));
    }
    for name in [
        "features/quick/app/mod.rs",
        "features/quick/app/act.rs",
        "features/quick/app/open.rs",
        "features/notify/app.rs",
        "features/dnd/app/mod.rs",
        "features/dnd/app/end.rs",
        "shell/socket/glue/mod.rs",
        "shell/socket/glue/cap.rs",
        "features/launcher/host/mod.rs",
        "features/launcher/surface/mod.rs",
        "features/launcher/surface/open.rs",
        "features/hooks/app.rs",
        "watch/app.rs",
        "watch/reload.rs",
        "watch/scan.rs",
        "watch/watches/mod.rs",
        "watch/watches/arm.rs",
    ] {
        calls.extend(
            log_calls(&src(name)).into_iter().filter(|c| c.to_lowercase().contains("shield")).map(|c| (name.to_string(), c.to_string())),
        );
    }
    // The watch's one line built apart (`shield_unwatched_line`): its `format!` is read the same
    // way, from its body in the code view, so a comment can neither end it early nor pass for a log
    // call.
    let watch = src("watch/watches/mod.rs");
    calls.push(("watch/watches/mod.rs".into(), function_body(&watch, "fn shield_unwatched_line(").to_string()));
    // The theme watch's own line for the flag's rearm.
    calls.extend(
        log_calls(&watch)
            .into_iter()
            .filter(|c| c.contains("mask not restored"))
            .map(|c| ("watch/watches/mod.rs".to_string(), c.to_string())),
    );
    calls.sort();
    calls.dedup();
    assert!(calls.len() >= 10, "the Shield's log calls were found: {}", calls.len());
    let mut reached = std::collections::BTreeSet::new();
    for (name, call) in &calls {
        let (quoted, rest) = literals_and_rest(call);
        for l in &quoted {
            assert!(CLOSED.contains(&l.as_str()), "a literal outside the closed list in {name}: {l:?} in {call}");
            reached.insert(l.clone());
        }
        for word in rest.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            assert!(!FORBIDDEN.contains(&word), "a log call in {name} names `{word}`: {call}");
        }
    }
    for entry in CLOSED {
        assert!(reached.contains(entry), "entry never used: {entry}");
    }
    // The `<reason>` slot of the failure lines is `Reason::text`.
    for call in calls.iter().map(|(_, c)| c).filter(|c| c.contains("failed ({})")) {
        assert!(call.contains("why.text()"), "{call}");
    }
}

/// The flag is watched in the theme watch's one inotify instance; the
/// Shield's own files create none.
#[test]
fn the_shield_watch_is_the_theme_watchs_instance() {
    let files = source_files();
    for name in listed("features/shield", &[], SHIELD_FILES) {
        let t = production_code(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1);
        for never in ["Inotify::new", "inotify_", "inotify::"] {
            assert!(!t.contains(never), "{never} in {name}");
        }
    }
    let watch: String = files.iter().filter(|(p, _)| relative_path(p).starts_with("watch/")).map(|(_, t)| production_code(t)).collect();
    assert_eq!(watch.matches("Inotify::new()").count(), 1, "one inotify instance, the theme watch's, carries both targets");
}

/// The pure model, the parser, the runner and the panel
/// detail have no panicking path (a USB name is hostile text).
#[test]
fn the_shield_files_have_no_panicking_path() {
    let files = source_files();
    for name in listed("features/shield", &[], SHIELD_FILES) {
        let t = &files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in [".expect(", ".unwrap()", "panic!(", "unreachable!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
        for code in production_code_without_comments(t).lines() {
            if let Some(why) = panicking_index(code) {
                panic!("{why} in {name}'s production code");
            }
        }
    }
}

/// An action (on, off, allow) never goes through a pipe it could
/// be cut by (`capture` drops its read end at a deadline: a privileged helper we cannot kill would die
/// of SIGPIPE half way through its work); only the listing does. And the daemon's shutdown stops what
/// it can still reach.
#[test]
fn a_shield_action_is_never_a_capture_and_shutdown_stops_the_commands() {
    let files = source_files();
    let t = production_code_without_comments(
        &files.iter().find(|(p, _)| relative_path(p) == "alpheus-shield/shield/run/mod.rs").expect("alpheus-shield/shield/run/mod.rs").1,
    );
    let body = function_body(&t, "pub fn run_job(");
    let list_at = body.find("exec.capture(").expect("the listing's capture");
    let silent_at = body.find("exec.run_silent(").expect("the actions' run_silent");
    assert!(silent_at < list_at, "the actions' branch comes first and returns before the listing's capture");
    assert_eq!(body.matches("exec.capture(").count(), 1);
    // A failed switch and a deadline are judged after one look at the flag.
    let app = production_code_without_comments(
        &files.iter().find(|(p, _)| relative_path(p) == "features/shield/app/leaf.rs").expect("features/shield/app/leaf.rs").1,
    );
    let mail = function_body(&app, "fn mail(");
    assert!(
        mail.find("self.readable(quick_open, now)").expect("a read in mail") < mail.find("model.done(").expect("model.done"),
        "mail reads the flag before it judges a failed switch"
    );
    let tick = function_body(&app, "fn tick(");
    assert!(
        tick.find("self.readable(quick_open, now)").expect("a read in tick") < tick.find("model.expired(").expect("expired"),
        "tick reads the flag before it judges the deadline, watched or not"
    );
    assert!(!tick.contains("flag_is_watched"), "the deadline's read does not depend on the watch");
    let startup = production_code_without_comments(
        &files.iter().find(|(p, _)| relative_path(p) == "startup/run/stop.rs").expect("startup/run/stop.rs").1,
    );
    assert!(function_body(&startup, "fn shut_down(").contains("exec.stop_running()"), "shut_down must stop the running commands");
}
/// The string literals of `call` (escapes skipped) and what is left of it once they are removed.
fn literals_and_rest(call: &str) -> (Vec<String>, String) {
    let (mut quoted, mut rest, mut cur, mut inside, mut escaped) = (Vec::new(), String::new(), String::new(), false, false);
    for c in call.chars() {
        if inside {
            if escaped {
                cur.push(c);
                escaped = false;
            } else if c == '\\' {
                cur.push(c);
                escaped = true;
            } else if c == '"' {
                inside = false;
                quoted.push(std::mem::take(&mut cur));
                rest.push('"');
            } else {
                cur.push(c);
            }
        } else {
            if c == '"' {
                inside = true;
            }
            rest.push(c);
        }
    }
    (quoted, rest)
}

/// What the quick panel and the launcher ask of Shield travels as an `Out` the root maps, in the order
/// the old lenders ran: Shield's view fresh before the panel is built, the Shield row's repaint only
/// when the view did not move, the read the panel wants last; the Shield picker's box closed before
/// Shield is asked, and Shield asked before the client hears. `App` has no test harness, so the order
/// is pinned in the source.
#[test]
fn the_asks_of_the_panel_and_the_launcher_reach_shield_through_the_root() {
    let files = source_files();
    let src = |name: &str| {
        production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1)
    };
    let outs = src("startup/route/outs.rs");
    let quick = function_body(&outs, "pub(crate) fn map_quick(");
    let at = |needle: &str| quick.find(needle).unwrap_or_else(|| panic!("{needle} in map_quick: {quick}"));
    assert!(at("before_panel(") < at("self.quick_open("), "the view is fresh before the panel is built: {quick}");
    assert!(at("s.ask(") < at("QuickOut::after_shield("), "the row's repaint is decided on the view read after the ask: {quick}");
    assert!(
        at("s.ask(") < at("failed_due(") && at("panel_wants_read(") < at("self.quick.then("),
        "the read the panel wants is said by the chain's end, `QuickApp::then`: {quick}"
    );
    let launcher = function_body(&outs, "pub(crate) fn map_launcher(");
    let (picked, reply) = (launcher.find("s.picked("), launcher.find("p.reply("));
    assert!(matches!((picked, reply), (Some(p), Some(r)) if p < r), "Shield is asked before the client hears: {launcher}");
    let open = src("features/launcher/surface/open.rs");
    let arm = &open[open.find("ScriptOwner::Shield(ids)").expect("the picker's arm")..];
    let arm = &arm[..arm.find("Out::ShieldPicked").expect("the ask")];
    assert!(arm.contains("launcher_close("), "the box is closed before the root asks Shield: {arm}");
    let app = ["features/quick/app/mod.rs", "features/quick/app/act.rs", "features/quick/app/open.rs"].map(src).concat();
    for (f, out) in [
        ("pub(crate) fn quick_closed(", "Out::Forget"),
        ("pub(crate) fn quick_tick(", "Out::FailedDue"),
        ("pub(crate) fn quick_toggle(", "Out::Open {"),
    ] {
        assert!(function_body(&app, f).contains(out), "{f} asks `{out}` of the root");
    }
    let action = function_body(&app, "pub(crate) fn quick_action(");
    assert!(action.contains("return Out::ToggleDnd") && action.contains("return Out::Shield(ask, self.bar.shield)"), "{action}");
    let (quick_app, launcher_app) = (
        ["features/quick/app/mod.rs", "features/quick/app/act.rs", "features/quick/app/open.rs"].map(src).concat(),
        src("features/launcher/surface/open.rs"),
    );
    for (name, code) in [("quick/app/mod.rs", &quick_app), ("launcher/surface/open.rs", &launcher_app)] {
        assert!(
            !code.contains("self.shield.")
                && !code.contains("app.shield.")
                && !code.contains("with_shield(")
                && !code.contains("with_dnd("),
            "{name} asks Shield or do-not-disturb itself"
        );
    }
}
