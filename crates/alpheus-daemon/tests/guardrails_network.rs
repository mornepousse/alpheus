//! The captive portal's guardrails, read from the daemon's sources: every log line of the feature is
//! a fixed word, and the three places that feed it are where they must be. Separate from
//! `guardrails.rs`, which sits at its ceiling; the scanners are the same (`support/code.rs`).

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
    statements(code, "log(")
}

/// Every call of `code` that starts with `head` as a whole word, to its closing parenthesis.
fn statements(code: &str, head: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices(head) {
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

/// The length of the block `code` opens with (`code` starts at its `{`), to its closing brace; the
/// whole of `code` when it never closes.
fn block_len(code: &str) -> usize {
    let mut depth = 0usize;
    for (i, c) in code.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// Whether a log statement is a fixed word, or formats only the executor's word.
fn leak_in(statement: &str) -> Option<String> {
    let holes = statement.matches('{').count();
    if holes != statement.matches("{}").count() || statement.matches("{}").count() != statement.matches("exec_word(").count() {
        return Some("a placeholder that is not the executor's word".into());
    }
    ["uri", "url", "argv", "ssid", "uuid"]
        .iter()
        .find(|never| statement.to_lowercase().contains(**never))
        .map(|never| format!("{never} in a log"))
}

/// What the feature logs is two fixed words and the executor's error word, never a URL, an argument,
/// an SSID or a profile's uuid. Every file of `features/portal/` is read, so a new one is pinned the day it exists,
/// and with them `alpheus-config/config/network.rs`, the feature's config
/// (the Wi-Fi share card is the `alpheus-wifi-qr` program: the daemon has no file for it).
#[test]
fn portal_and_share_logs_carry_no_private_value() {
    let (mut files, mut seen) = (0, 0);
    for (name, text) in source_files() {
        // The feature's `[network]` table and its check are the config tree's file.
        if !(name.starts_with("features/portal/")
            || name.starts_with("alpheus-notify/portal/")
            || name == "alpheus-config/config/network.rs")
        {
            continue;
        }
        files += 1;
        let code = production_code_without_comments(&text);
        assert!(!code.contains("log::write("), "{name} logs in a way the scan does not read");
        // The line may be built apart (`format!`) and logged by name: both are read.
        for s in log_statements(&code).into_iter().chain(statements(&code, "format!(")) {
            seen += 1;
            assert_eq!(leak_in(&s), None, "{name}: {s}");
        }
    }
    assert!(files >= 3, "the feature's files were found: {files}");
    assert!(seen >= 2, "the portal's log statements were found: {seen}");
}

/// The guard bites: a line that names the URL, an argument or an SSID is refused.
#[test]
fn a_leaking_line_would_be_seen() {
    for leak in [
        "log(&format!(\"portal: open {url}\"))",
        "log(&format!(\"portal: {}\", argv.join(\" \")))",
        "log(&format!(\"portal: {ssid}\"))",
        "log(&format!(\"portal: open ({})\", exec_word(&e), uuid))",
    ] {
        let found = log_statements(leak);
        assert_eq!(found.len(), 1);
        assert!(leak_in(&found[0]).is_some(), "{leak}");
    }
    let fine = log_statements("log(&format!(\"portal: open could not start ({})\", exec_word(&e)))");
    assert_eq!(leak_in(&fine[0]), None);
}

/// The portal is fed by the bar's messages (after the automatic behaviours'), by the server taking its
/// name, and answers a click on a bubble: `App` has no test harness, so the three calls are pinned in
/// the source. The machine never starts anything from a state alone: only `clicked` and `open` spawn.
#[test]
fn the_portal_is_fed_from_three_places_and_spawns_only_on_a_click() {
    let files = source_files();
    let code = |name: &str| production_code_without_comments(&files.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name}")).1);
    let route = code("startup/route/mod.rs");
    let order = &route[route.find("const FEED_ORDER").expect("FEED_ORDER")..];
    let (auto, portal) = (order.find("Feeder::Auto,"), order.find("Feeder::Portal,"));
    assert!(matches!((auto, portal), (Some(a), Some(p)) if a < p), "the feed order puts the portal after auto");
    let view = code("features/notify/app.rs");
    let body = &view[view.find("fn notify_view(").expect("notify_view")..];
    let edge = body.find("view.serving && !before.is_some_and(|b| b.serving)").expect("the serving edge");
    let fed = body.find("self.portal_feed(&Msg::Notifications(view))").expect("the edge feeds the portal");
    let open = edge + body[edge..].find('{').expect("the edge's block");
    let close = open + block_len(&body[open..]);
    assert!(fed > open && fed < close, "the feed sits inside the serving edge's block");
    assert!(
        code("features/notify/bubbles_surface.rs")
            .contains("NoticeOwner::Portal, id, _)) if invoked => self.portal.clicked(id, &*self.exec)"),
        "a click reaches the portal"
    );
    let app = code("features/portal/app/mod.rs");
    let feed = &app[app.find("fn feed(").unwrap()..app.find("fn given(").unwrap()];
    assert!(!feed.contains("spawn") && !feed.contains("run("), "a state opens nothing");
    assert_eq!(app.matches(".spawn(").count(), 1, "one spawn, in `run`");
}
