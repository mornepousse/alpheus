//! The quick panel's acting Bluetooth connection (`features/quick/bt_app.rs`): the rules its
//! object keeps, read in the source. Separate from `guardrails.rs`, which sits at its ceiling.
//!
//! See: docs/features/quick-settings.md.

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};

#[path = "support/files.rs"]
mod files;

/// The production files of the daemon and of the crates cut from it, as `guardrails.rs` reads them.
fn source_files() -> Vec<(PathBuf, String)> {
    files::daemon_files().into_iter().filter(|(p, _)| !files::is_test_file(p)).collect()
}

fn relative_path(p: &Path) -> String {
    files::daemon_path(p)
}

fn src(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    production_code_without_comments(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// The acting connection goes with the panel and is let go without a call when BlueZ goes.
#[test]
fn the_bluetooth_connection_goes_with_the_panel() {
    let (quick_app, bt_app) =
        (["features/quick/app/mod.rs", "features/quick/app/act.rs"].map(src).concat(), src("features/quick/bt_app.rs"));
    let closed = function_body(&quick_app, "pub(crate) fn quick_closed(");
    assert!(closed.contains("BtScope::Closed") && closed.contains("self.quick.bt_close("), "{closed}");
    let flush = function_body(&quick_app, "pub(crate) fn quick_flush(");
    let (leaving, run) = (flush.find("bt_leaving()"), flush.find("self.bt_run("));
    assert!(matches!((leaving, run), (Some(l), Some(r)) if l < r), "the leaving orders sent before the body goes: {flush}");
    for f in ["pub(crate) fn quick_refresh(", "pub(crate) fn quick_take("] {
        assert!(function_body(&quick_app, f).contains("self.quick_bt_sync()"), "{f}: the tap and the connection follow the panel");
    }
    let applier = src("shell/popup/applier.rs");
    assert!(
        function_body(&applier, "pub(crate) fn route_answers(").contains("self.quick_bt_sync()"),
        "the answer Opened: the tap follows the panel"
    );
    let take = ["fn quick_take(", "fn quick_take_bt(", "fn quick_take_wifi("].map(|f| function_body(&quick_app, f)).concat();
    assert!(take.contains("taken_bt(") && take.contains("snapshot()") && take.contains("open_current("), "{take}");
    let (dropped, panel) = (take.find("app.bt_drop()"), take.find("panel_bt("));
    assert!(matches!((dropped, panel), (Some(d), Some(p)) if d < p), "BlueZ gone: dropped before the panel's orders: {take}");
    // The headset is read before the sink list, which marks a panel-scope message.
    let (headset, sinks) = (take.find("taken_headset("), take.find("taken_sinks("));
    assert!(matches!((headset, sinks), (Some(h), Some(s)) if h < s), "the headset before the sinks: {take}");
    let tick = function_body(&quick_app, "pub(crate) fn quick_tick(");
    assert!(tick.contains("bt_logs") && tick.contains("bt_orders") && tick.contains("bt_run("), "{tick}");
    let close = function_body(&bt_app, "pub(crate) fn bt_close(");
    assert!(close.contains("self.bt_unwatch(") && close.contains(".close()"), "{close}");
    let drop = function_body(&bt_app, "fn bt_let_go(");
    assert!(function_body(&bt_app, "pub(crate) fn bt_drop(").contains("self.bt_let_go()"), "bt_drop is bt_let_go's action taken");
    assert!(drop.contains("self.quick.bt_forget(") && !drop.contains(".close()"), "no UnregisterAgent to a gone owner: {drop}");
    // A call in flight ends without `failed` (its answer can no longer come).
    assert!(drop.contains("ActError::Gone"), "the panel's action ends silently: {drop}");
    // A connection lost under us is reopened by the syncs once per open, not forever.
    let readable = function_body(&bt_app, "pub(crate) fn bt_readable(");
    assert!(readable.contains("lost(&mut self.popup)") && readable.contains("self.bt_let_go()"), "{readable}");
    // A `Gone` on a live connection (a stale owner) lets it go, counted as a loss.
    let stale = readable.find("stale_owner(").expect("bt_readable reads a stale owner");
    assert!(readable[stale..].find("self.bt_let_go()").is_some(), "{readable}");
    // No action taken inside a batch (it may run orders that read again, nested), and
    // nothing of a batch handled once its connection went.
    let batch = function_body(&readable[readable.find("for event in events").expect("the batch")..], "for event in events");
    for nested in ["self.quick_action(", "self.bt_answer(", "self.bt_drop()", "self.bt_run(", "self.bt_readable()"] {
        assert!(!batch.contains(nested), "{nested} inside the batch: {batch}");
    }
    assert!(
        batch.contains("if self.quick.bt_act.is_none() {\n                    break;"),
        "the rest of a gone connection's batch: {batch}"
    );
    let after = &readable[readable.find(batch).expect("the batch") + batch.len()..];
    assert!(after.contains("self.quick_action(action)"), "the batch's actions taken after it: {after}");
    let run = function_body(&bt_app, "pub(crate) fn bt_run(");
    assert!(run.contains("opens_for(") && run.contains(".flush()"), "{run}");
    // libdbus's flush also reads: what it read is delivered by the next `read`, the fd may stay quiet.
    let (flushed, read) = (run.rfind(".flush()"), run.rfind("self.bt_readable()"));
    assert!(matches!((flushed, read), (Some(f), Some(r)) if f < r), "read after the flush: {run}");
}

/// The connection goes off the loop in one place; closing it in order sends the rest (the agent's
/// `UnregisterAgent`), letting it go sends nothing, to an owner that may be a new one.
#[test]
fn the_connection_leaves_the_loop_in_one_place_and_a_let_go_sends_nothing() {
    let code = src("features/quick/bt_app.rs");
    assert!(function_body(&code, "fn bt_unwatch(").contains(".remove("), "the source goes off the loop");
    let (close, forget) = (function_body(&code, "pub(crate) fn bt_close("), function_body(&code, "pub(crate) fn bt_forget("));
    assert!(close.contains("self.bt_unwatch(") && close.contains(".close()"), "closed in order: {close}");
    assert!(forget.contains("self.bt_unwatch(") && !forget.contains(".close()"), "no UnregisterAgent to a gone owner: {forget}");
}

/// A log line never names a device (BlueZ paths embed the address), and
/// the glue formats nothing with Debug but an `io::ErrorKind` (an `ActCall`, an `AgentRequest` or a
/// `BtEvent` carries an object path). The code alone, so a commented example of a line that would
/// leak is not read as one.
#[test]
fn the_bluetooth_logs_name_no_device() {
    let files = source_files();
    let mut lines = 0;
    for name in [
        "alpheus-quick/details/bt/mod.rs",
        "alpheus-quick/details/bt/action.rs",
        "alpheus-quick/details/bt/code.rs",
        "alpheus-quick/details/bt/order.rs",
        "alpheus-quick/details/bt/step.rs",
        "alpheus-quick/details/bt/calls.rs",
        "alpheus-quick/details/bt/timing.rs",
        "features/quick/bt_app.rs",
        "alpheus-sources-dbus/bluetooth/bt_act/mod.rs",
        "alpheus-sources-dbus/bluetooth/bt.rs",
    ] {
        let prod =
            production_code_without_comments(&files.iter().find(|(p, _)| relative_path(p) == name).unwrap_or_else(|| panic!("{name}")).1);
        for line in prod.lines().filter(|l| l.contains("log(") || l.contains("\"quick: ")) {
            lines += 1;
            for word in ["path", "device", "label", "alias", "name", "address"] {
                let braced = format!("{{{word}"); // {path}, {path:?}
                let token = line.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|t| t == word);
                assert!(!line.contains(&braced) && !token, "{name}: a log line may name a device (`{word}`): {line}");
            }
        }
    }
    assert!(lines >= 3, "the log lines were not found: the check is hollow");
    let bt_app = production_code_without_comments(
        &files.iter().find(|(p, _)| relative_path(p) == "features/quick/bt_app.rs").expect("features/quick/bt_app.rs").1,
    );
    for line in bt_app.lines().filter(|l| l.contains(":?") || l.contains(":#?")) {
        assert!(line.contains(".kind()"), "bt_app.rs: Debug of anything but an io::ErrorKind: {line}");
    }
}
