//! The automatic behaviours' guardrails, read from the daemon's sources: every log line is a fixed
//! word. Separate from `guardrails.rs`, which sits at its ceiling; the scanners are the same
//! (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code_without_comments;
#[path = "support/files.rs"]
mod files;

/// Every production file of `src/` (and of `alpheus-base`, named `alpheus-base/<path>`) with its path under it (the `tests.rs` files gone).
fn source_files() -> Vec<(String, String)> {
    files::daemon_files()
        .into_iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs")))
        .map(|(p, t)| (files::daemon_path(&p), t))
        .collect()
}

/// Every `log(` call of `code`, from `log(` to its closing parenthesis (strings aware, so a `)` inside
/// a format string ends nothing), however many lines it spans.
fn log_statements(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("log(") {
        // Not `catalog(`, `dialog(`…: the call is a whole word.
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let (mut in_str, mut escaped, mut depth, mut end) = (false, false, 0usize, code.len());
        for (i, c) in code[at..].char_indices() {
            match (in_str, escaped, c) {
                (true, true, _) => escaped = false,
                (true, false, '\\') => escaped = true,
                (true, false, '"') => in_str = false,
                (false, _, '"') => in_str = true,
                (false, _, '(') => depth += 1,
                (false, _, ')') => {
                    depth -= 1;
                    if depth == 0 {
                        end = at + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(code[at..end].to_string());
    }
    out
}

/// A way to log that `log_statements` would not read: a direct `log::write(` call, or `log::write`
/// imported under a name other than `log`.
fn unscanned_log(code: &str) -> Option<String> {
    if code.contains("log::write(") {
        return Some("log::write(".into());
    }
    code.match_indices("use alpheus_base::log")
        .map(|(at, _)| &code[at..code[at..].find(';').map_or(code.len(), |e| at + e)])
        .find(|import| import.contains("write") && !import.contains("write as log"))
        .map(str::to_string)
}

/// A log line is a command's own word (`what`, a literal of the order that made it) and the executor's
/// error word, never an argument, a device, an SSID or a player. Every file of the feature is read,
/// so a new one is pinned the day it exists.
#[test]
fn auto_logs_carry_no_private_value() {
    let (mut files, mut seen) = (0, 0);
    for (name, text) in source_files() {
        if !(name.starts_with("features/auto/")
            || name.starts_with("alpheus-shield/auto/")
            || name == "alpheus-sources-dbus/dbus/uplink/mod.rs")
        {
            continue;
        }
        files += 1;
        let code = production_code_without_comments(&text);
        assert_eq!(unscanned_log(&code), None, "{name} logs in a way the scan does not read");
        for s in log_statements(&code) {
            seen += 1;
            let holes = s.matches('{').count();
            assert!(
                holes == s.matches("{what}").count() + s.matches("{}").count(),
                "a placeholder other than the order's word or the executor's: {s}"
            );
            assert!(s.matches("{}").count() == s.matches("exec_word(").count(), "a `{{}}` that is not the executor's word: {s}");
            for never in ["argv", "device", "name", "ssid", "player", "unique", "{e}"] {
                assert!(!s.contains(never), "{never} in an auto log statement: {s}");
            }
        }
    }
    assert!(files >= 4, "the feature's files were found: {files}");
    assert!(seen >= 2, "the auto log statements were found: {seen}");
}

#[test]
fn log_statements_span_lines_and_ignore_a_paren_in_a_string() {
    let found = log_statements("log(&format!(\n    \"a) {what}\",\n    what\n));\ncatalog(\"x\");\nlog(\"y\");");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].ends_with("))") && found[0].contains("a) {what}"), "{found:?}");
}

/// The guard bites: a line that names an argument or a device is refused.
#[test]
fn a_leaking_line_would_be_seen() {
    let leak = log_statements("log(&format!(\"auto: {device}\"))");
    assert_eq!(leak.len(), 1);
    assert_ne!(leak[0].matches('{').count(), leak[0].matches("{what}").count() + leak[0].matches("{}").count());
}

/// The guard bites: another way to log is refused, the aliased import is not.
#[test]
fn another_way_to_log_would_be_seen() {
    assert!(unscanned_log("fn f() { alpheus_base::log::write(\"x\"); }").is_some());
    assert!(unscanned_log("use alpheus_base::log::write;\nfn f() { write(&format!(\"{ssid}\")); }").is_some());
    assert!(unscanned_log("use alpheus_base::log::{exec_word, write};").is_some());
    assert_eq!(unscanned_log("use alpheus_base::log::{exec_word, write as log};\nfn f() { log(\"x\"); }"), None);
}

/// Shield's wiring tells the automatic machine what happened, and never touches an SSID: `App` has no
/// test harness, so the calls are pinned in the source. The flag's reading, the command's report and the
/// first look each end in `tell_auto`; a failed switch ends in `shield_refused`; the machine is given
/// Shield's state with the uplink.
#[test]
fn shield_tells_the_automatic_machine_and_names_no_ssid() {
    let files = source_files();
    let code = |name: &str| production_code_without_comments(&files.iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1);
    let (leaf, root) = (code("features/shield/app/leaf.rs"), code("startup/route/shield.rs"));
    let shield = format!("{leaf}{}", code("features/shield/app/mod.rs"));
    assert_eq!(leaf.matches("Out::followed(").count() + leaf.matches(".auto(").count(), 3, "start, the flag's reading, a command's report");
    assert!(
        root.contains("Step::Auto(edge) =>") && root.contains("self.auto.shield_moved("),
        "the root tells the machine what the leaf answered"
    );
    // A command's report frees the slot (`.done(`) before the machine is told: told earlier, a switch
    // that met the held slot would be judged against the same held slot again.
    let mail = &leaf[leaf.find("fn mail(").expect("mail")..];
    let mail = &mail[..mail.find("\n    }\n").expect("its end")];
    let (done, told) = (mail.find(".done(").expect("the report is handled"), mail.find("Out::followed(None)").expect("then told"));
    assert!(done < told, "Out::followed(None) comes after `.done(` in mail");
    assert!(root.contains("self.auto.shield_refused()"), "a failed switch is not retried on that connection");
    assert!(!shield.to_lowercase().contains("ssid"), "Shield's wiring never touches an SSID");
    for s in log_statements(&shield) {
        for never in ["auto", "uplink", "trusted", "ssid"] {
            assert!(!s.contains(never), "{never} in a Shield log statement: {s}");
        }
    }
    assert!(code("features/auto/app/mod.rs").contains("ctx.shield = shield"), "the uplink is judged with Shield's state");
    assert!(
        code("startup/route/mod.rs").contains("self.shield.as_ref().and_then(|s| s.model.state())"),
        "the root reads Shield's state for the machine"
    );
}

/// Smart audio reads the players through the media consumer and gives the machine back: `App` has no
/// test harness, so the calls are pinned in the source. The machine reads the players through the root's
/// closure, never keeping them, and a player's order goes to `control_player`.
#[test]
fn smart_audio_reads_the_players_through_the_root_and_controls_one_named_player() {
    let files = source_files();
    let app = files.iter().find(|(p, _)| p == "features/auto/app/mod.rs").expect("features/auto/app/mod.rs");
    let code = production_code_without_comments(&app.1);
    // A player's order is carried out by the root's mapper (`map_auto`), by the player's unique name.
    let outs = files.iter().find(|(p, _)| p == "startup/route/outs.rs").expect("startup/route/outs.rs");
    let mapped = production_code_without_comments(&outs.1);
    assert!(mapped.contains("mpris.control_player(out, &unique, control)"), "one named player, never the active one");
    // The players are read through the media consumer, lent by the root's closure (`BusApp::read_players`).
    assert!(code.contains("hear(headset, s.as_ref(), Instant::now(), read)"), "`on_message` reads the players through `hear`");
    let bus = files.iter().find(|(p, _)| p == "startup/bus/mod.rs").expect("startup/bus/mod.rs");
    assert!(production_code_without_comments(&bus.1).contains("f(media.players())"), "`read_players` lends the consumer's players");
    let route = files.iter().find(|(p, _)| p == "startup/route/mod.rs").expect("startup/route/mod.rs");
    assert!(production_code_without_comments(&route.1).contains("bus.read_players(read)"), "the root lends the players");
}

/// Every gamma-control token is named in `features/auto/gamma/mod.rs` only (see "Night light writes gamma,
/// from one file" in `docs/decisions.md`).
#[test]
fn gamma_only_in_gamma_rs() {
    let mut seen = false;
    for (name, text) in source_files() {
        for token in ["zwlr_gamma_control", "ZwlrGammaControl"] {
            if text.contains(token) {
                assert_eq!(name, "features/auto/gamma/mod.rs", "\"{token}\" outside the protocol file");
                seen = true;
            }
        }
    }
    assert!(seen, "the protocol file names the protocol");
}

/// No key, no global bound: the gamma manager is bound in two places of one file only, each after
/// its own guard. At start, `AutoApp::bound` binds after the guard that returns when `[auto]
/// night_light` is unset; at a change from the control center, `auto_changed` binds only when
/// `night_move` says the key went from unset to set (`NightMove::Bind`).
#[test]
fn the_gamma_global_is_bound_only_with_the_key() {
    let mut calls = 0;
    for (name, text) in source_files() {
        let code = production_code_without_comments(&text);
        let n = code.matches("Gamma::bind(").count();
        if n > 0 {
            assert_eq!(name, "features/auto/app/night/mod.rs", "the manager is bound from `AutoApp::bound` and `auto_changed` only");
        }
        calls += n;
    }
    assert_eq!(calls, 2, "one bind at start, one at a change of the key");
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/auto/app/night/mod.rs")).unwrap();
    let code = production_code_without_comments(&text);
    let bound = code::function_body(&code, "fn bound(");
    let guard = bound.find("let Some(cfg) = &config.auto.night_light else { return auto };").expect("the guard of `bound`");
    let bind = bound.find("Gamma::bind(").expect("the bind of `bound`");
    assert!(guard < bind, "the key's guard comes before the bind");
    let changed = code::function_body(&code, "pub(crate) fn auto_changed(");
    let guard = changed.find("night_move(want.as_ref()) == NightMove::Bind").expect("the guard of `auto_changed`");
    let bind = changed.find("Gamma::bind(").expect("the bind of `auto_changed`");
    assert!(guard < bind, "the bind waits for the key to go from unset to set");
}

/// The night light owns no timer (the clock's tick is its wake-up), and a failed control repaints an
/// open quick panel, which may now read `in use`.
#[test]
fn the_night_light_has_no_timer_and_a_failed_control_refreshes_the_panel() {
    let files = source_files();
    let code = |name: &str| production_code_without_comments(&files.iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1);
    let night = code("features/auto/app/night/mod.rs");
    for token in ["Timer", "calloop", "loop_handle"] {
        assert!(!night.contains(token), "`{token}`: the light rides the clock's tick");
    }
    let gamma = code("features/auto/gamma/mod.rs");
    let failed = &gamma[gamma.find("Event::Failed =>").expect("the failed arm")..];
    let failed = &failed[..failed.find("_ => {}").expect("its end")];
    assert!(failed.contains("app.quick_refresh()"), "a failed control repaints the open panel");
}
