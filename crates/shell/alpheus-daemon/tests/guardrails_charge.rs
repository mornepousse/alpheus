//! The charge limit's guardrails, read from the daemon's sources: the acting connection sends one
//! pinned method from one place, no panicking path, log lines are fixed words. Separate from
//! `guardrails.rs`, which sits at its ceiling; the scanners are the same (`support/code.rs`).

#[path = "support/code.rs"]
mod code;
use code::{production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;

/// Every production file of `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) with its path under it (the `tests.rs` files gone).
fn source_files() -> Vec<(String, String)> {
    files::daemon_files().into_iter().filter(|(p, _)| !files::is_test_file(p)).map(|(p, t)| (files::daemon_path(&p), t)).collect()
}

fn file(name: &str) -> String {
    source_files().into_iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1
}

/// The charge limit's acting connection: the only D-Bus file that sends `EnableChargeThreshold`,
/// one builder, one sender, auto-start off; never a name requested, never a served object, never
/// a blocking call, never another method.
#[test]
fn the_charge_limit_connection_sends_only_enable_charge_threshold() {
    let text = file("alpheus-sources-dbus/battery/charge/act/mod.rs");
    // The counts are of calls, so they are read from the code alone; the forbidden names below keep
    // the comments, as every word list does.
    let code = production_code_without_comments(&text);
    let prod = production_code(&text);
    assert_eq!(code.matches("Message::new_method_call(").count(), 1, "every call is built by `message`");
    assert_eq!(code.matches(".send(").count(), 1, "every message leaves through `post`");
    assert_eq!(code.matches("set_auto_start(false)").count(), 1, "in `message`: no call starts UPower");
    assert_eq!(code.matches("\"EnableChargeThreshold\"").count(), 1, "the one member this file names");
    for never in [
        "send_with_reply_and_block",
        "RequestName",
        "request_name",
        "Crossroads",
        "new_signal(",
        "method_return(",
        ".error(",
        "\"SetChargeThreshold\"",
        "\"Set\"",
        "set_auto_start(true)",
        "set_destination(",
        "set_path(",
        "set_interface(",
        "set_member(",
        ".add_match(",
        "thread::",
        "Timer::",
    ] {
        assert!(!prod.contains(never), "{never} in charge/act.rs");
    }
}

/// `EnableChargeThreshold` is a word of `charge/act/mod.rs` alone, among the daemon's production files.
#[test]
fn enable_charge_threshold_is_sent_from_charge_act_alone() {
    let mut found = 0;
    for (name, t) in source_files() {
        let prod = production_code(&t);
        if name.starts_with("alpheus-sources-dbus/battery/charge/act/") {
            found += prod.matches("EnableChargeThreshold").count();
        } else {
            assert!(!prod.contains("EnableChargeThreshold"), "EnableChargeThreshold in {name}");
        }
    }
    assert!(found >= 1, "charge/act.rs was not found: the check is hollow");
}

#[test]
fn the_charge_limit_d_bus_files_have_no_panicking_path() {
    for name in [
        "alpheus-sources-dbus/battery/charge/mod.rs",
        "alpheus-sources-dbus/battery/charge/charging.rs",
        "alpheus-sources-dbus/battery/charge/act/mod.rs",
        "alpheus-sources-dbus/battery/charge/act/charge_act.rs",
    ] {
        let production = production_code(&file(name));
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
}

/// The pure keeper starts no thread or timer and runs no command; the acting connection starts
/// none either.
#[test]
fn the_charge_limit_starts_no_thread_timer_or_command() {
    for name in [
        "alpheus-sources-dbus/battery/charge/mod.rs",
        "alpheus-sources-dbus/battery/charge/charging.rs",
        "alpheus-sources-dbus/battery/charge/act/mod.rs",
        "alpheus-sources-dbus/battery/charge/act/charge_act.rs",
    ] {
        let prod = production_code(&file(name));
        for never in ["thread::", "Timer::", "Command::new", "spawn(", "spawn_argv(", "Instant::now", "sleep("] {
            assert!(!prod.contains(never), "{never} in {name}");
        }
    }
}

/// A charge limit log line is a fixed word: no placeholder, so no path, battery or error text.
#[test]
fn the_charge_limit_logs_fixed_words() {
    let mut lines = 0;
    for name in [
        "alpheus-sources-dbus/battery/charge/mod.rs",
        "alpheus-sources-dbus/battery/charge/charging.rs",
        "alpheus-sources-dbus/battery/charge/act/mod.rs",
        "alpheus-sources-dbus/battery/charge/act/charge_act.rs",
        "alpheus-sources-dbus/session/connected.rs",
        "alpheus-quick/details/battery.rs",
        "features/battery/app.rs",
        "features/quick/app/mod.rs",
        "features/quick/app/act.rs",
        "features/quick/app/open.rs",
    ] {
        let prod = production_code_without_comments(&file(name));
        // session.rs and the two app.rs have other domains' lines: only the charge limit's are pinned.
        for line in prod.lines().filter(|l| {
            (l.contains("log(") || l.contains("log::write("))
                && (!matches!(
                    name,
                    "alpheus-sources-dbus/session/connected.rs"
                        | "features/quick/app/mod.rs"
                        | "features/quick/app/act.rs"
                        | "features/quick/app/open.rs"
                        | "features/battery/app.rs"
                ) || l.contains("charge limit"))
        }) {
            lines += 1;
            // The one placeholder allowed: `{word}`, bound to the error's fixed word.
            let line = line.replace(", word = alpheus_base::log::error_word(&e)", "").replace("{word}", "");
            assert!(!line.contains('{'), "{name}: a charge limit log line is a fixed word: {line}");
        }
    }
    assert!(lines >= 2, "the log lines were not found: the check is hollow");
}

/// Without the key nothing is made or polled: the acting connection exists, and is registered with
/// the bus's poll, only in the branch the key opens (`start`).
#[test]
fn the_acting_connection_is_made_and_polled_only_with_the_key() {
    let prod = production_code_without_comments(&file("alpheus-sources-dbus/session/start.rs"));
    let start = &prod[prod.find("pub fn start(").expect("start")..];
    let made = start.find("DbusChargeAct::new()").expect("the acting connection is made in start");
    let key = start.find("charge_limit.filter(").expect("gated by the key");
    assert!(key < made && start[key..made].find(';').is_none(), "made only from the key's Option");
    assert_eq!(start.matches("DbusChargeAct::new()").count(), 1);
    assert_eq!(start.matches("waking_later(").count(), 1);
    let (branch, later) =
        (start.find("let Some((key, act)) = &act else").expect("the key's branch"), start.find("waking_later(").expect("registered"));
    assert!(branch < later, "registered after the branch that returns without the key");
    assert_eq!(start.matches("Keeper::new(").count(), 1);
}
