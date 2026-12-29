//! The guardrails of the Wi-Fi QR program, read from the sources of `alpheus-wifi-qr` and
//! `alpheus-card`: the program hardens itself before it reads anything, a log line is a fixed word,
//! nothing that holds the network's password derives or prints `Debug`, the buffer nmcli's password
//! came in is wiped, the card's turn is asked after the read, and the close timer is armed once. The
//! scanners are the ones of `guardrails_polkit.rs` (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code_without_comments;
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// A crate's production files (tests gone, comments gone) with their path under `src/`.
fn crate_code(krate: &str, floor: usize) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src");
    let files = files_under(&dir);
    assert!(files.len() >= floor, "{krate}: {} files", files.len());
    files
        .into_iter()
        .filter(|(p, _)| !files::is_test_file(p))
        .map(|(p, t)| (p.strip_prefix(&dir).unwrap().display().to_string(), production_code_without_comments(&t)))
        .collect()
}

/// The two crates, each file named with its crate.
fn qr_files() -> Vec<(String, String)> {
    [("alpheus-wifi-qr", 6), ("alpheus-card", 18)]
        .into_iter()
        .flat_map(|(k, floor)| crate_code(k, floor).into_iter().map(move |(f, t)| (format!("{k}/{f}"), t)))
        .chain(common_files())
        .collect()
}

/// The files of `alpheus-common` these guards read: the password buffer and the hardening every card shares.
fn common_files() -> Vec<(String, String)> {
    ["secret/buffer/mod.rs", "secret/buffer/page.rs", "process/harden.rs"]
        .into_iter()
        .map(|n| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src").join(n);
            let text = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("alpheus-common {n}"));
            (format!("alpheus-common/{n}"), production_code_without_comments(&text))
        })
        .collect()
}

fn file<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|(f, _)| f == name).unwrap_or_else(|| panic!("{name} missing")).1
}

/// The text between the parentheses of each call of `name(` in `code`, balanced; a call is not the
/// tail of a longer identifier (`blog(`) nor a definition (`fn log(`).
fn calls<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("{name}(");
    let mut out = Vec::new();
    for (at, _) in code.match_indices(&open) {
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') || code[..at].trim_end().ends_with("fn") {
            continue;
        }
        let start = at + open.len();
        let mut depth = 1u32;
        for (i, c) in code[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(&code[start..start + i]);
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The brace-matched body of the first `signature` in `code` (comment-free).
fn body<'a>(code: &'a str, signature: &str) -> &'a str {
    let at = code.find(signature).unwrap_or_else(|| panic!("{signature} not found"));
    let open = at + code[at..].find('{').expect("a function has a body");
    let mut depth = 0u32;
    for (i, c) in code[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &code[open..open + i + 1];
                }
            }
            _ => {}
        }
    }
    panic!("{signature}: body never closes");
}

/// A log call's argument is one plain string literal: no `{` (a format hole), no concatenation, no
/// variable.
fn is_fixed_word(arg: &str) -> bool {
    let a = arg.trim();
    a.len() >= 2 && a.starts_with('"') && a.ends_with('"') && !a[1..a.len() - 1].contains(['"', '{', '}', '\\'])
}

#[test]
fn logs_are_fixed_words() {
    let files = qr_files();
    let mut qr = 0;
    for (name, code) in files.iter().filter(|(f, _)| !f.ends_with("/log.rs") && !f.ends_with("/log/mod.rs")) {
        for arg in calls(code, "log") {
            assert!(is_fixed_word(arg), "{name}: a log line that is not a fixed word: log({arg})");
            if name.starts_with("alpheus-wifi-qr/") {
                qr += 1;
            }
        }
        // stderr is the journal: nothing else reaches it, and stdout is nobody's channel.
        for print in ["println!", "eprintln!", "print!", "eprint!", "dbg!", "std::io::stderr"] {
            assert!(!code.contains(print), "{name}: {print}");
        }
    }
    assert!(qr >= 8, "{qr} Wi-Fi QR log calls found: the scan lost its sight");
    assert!(file(&files, "alpheus-card/log.rs").contains("pub fn log(word: &'static str)"));
}

#[test]
fn the_fixed_word_check_bites_on_a_formatted_line() {
    assert!(is_fixed_word("\"no secret\""));
    for bad in ["&format!(\"{ssid}\")", "\"network {ssid}\"", "word", "\"a\", b"] {
        assert!(!is_fixed_word(bad), "{bad}");
    }
}

/// The program installs the silent panic hook, then hardens itself, then sets cosmic-text's thread
/// count, all before it reads an argument, runs nmcli or draws.
#[test]
fn harden_comes_first_in_main() {
    let files = qr_files();
    let main = body(file(&files, "alpheus-wifi-qr/main.rs"), "fn main(");
    let at = |needle: &str| main.find(needle).unwrap_or_else(|| panic!("{needle} missing: {main}"));
    let harden = at("alpheus_card::harden::harden();");
    assert!(at("install_panic_hook();") < harden);
    for later in ["parse_args(", "app::run(", "SystemExecutor::new(", "std::env::args_os("] {
        assert!(harden < at(later), "{later} comes before harden: {main}");
    }
    assert!(at("set_var(\"RAYON_NUM_THREADS\", \"1\")") < at("app::run("));
    assert!(!main.contains("capture("), "main reads nothing itself: {main}");
    // The card's `harden` is the common `apply(Full)`, which sets both limits.
    let harden_fn = body(file(&files, "alpheus-card/harden.rs"), "pub fn harden(");
    assert!(harden_fn.contains("apply(Hardening::Full)"), "{harden_fn}");
    let apply = body(file(&files, "alpheus-common/process/harden.rs"), "pub fn apply(");
    assert!(apply.contains("libc::PR_SET_DUMPABLE, zero") && apply.contains("libc::RLIMIT_CORE"), "{apply}");
}

/// The text of the attributes in front of the item that begins with `decl`.
fn attributes_of<'a>(code: &'a str, decl: &str) -> &'a str {
    let at = code.find(decl).unwrap_or_else(|| panic!("{decl} not found"));
    let before = &code[..at];
    let start = before.rfind(['}', ';']).map_or(0, |i| i + 1);
    &before[start..]
}

/// What holds the network's name, the password or the payload carries no `Debug`, and no format hole
/// prints them.
#[test]
fn nothing_that_holds_the_secret_derives_debug() {
    let files = qr_files();
    for (name, decl) in [
        ("alpheus-wifi-qr/network/profile.rs", "pub struct Profile"),
        ("alpheus-wifi-qr/network/nm.rs", "pub enum Read"),
        ("alpheus-card/card/picture/mod.rs", "pub struct Picture"),
        ("alpheus-wifi-qr/card/qr/mod.rs", "pub struct Qr"),
        ("alpheus-common/secret/buffer/mod.rs", "pub struct Secret"),
    ] {
        let attrs = attributes_of(file(&files, name), decl);
        assert!(!attrs.contains("Debug"), "{name}: {decl} derives Debug: {attrs}");
    }
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-wifi-qr/")) {
        for line in code.lines().filter(|l| l.contains(":?") || l.contains("{:#?")) {
            assert!(!["secret", "payload", "password", "ssid", "profile"].iter().any(|w| line.contains(w)), "{name}: {line}");
        }
    }
}

#[test]
fn the_debug_check_bites() {
    let leaky = "#[derive(Debug, Clone)]\npub struct Profile { ssid: String }";
    assert!(attributes_of(leaky, "pub struct Profile").contains("Debug"));
}

/// The captured buffer of nmcli's password is wiped once its bytes are in the `Secret`, whatever
/// the read came to; the profile reads hold no secret.
#[test]
fn the_capture_buffer_is_wiped() {
    let files = qr_files();
    let nm = file(&files, "alpheus-wifi-qr/network/nm.rs");
    let read_secret = body(nm, "fn read_secret(");
    let steps = ["let Captured { mut stdout, end } = captured;", "secret_of(&stdout, &end)", "wipe_bytes(&mut stdout);"];
    let at: Vec<usize> = steps.iter().map(|s| read_secret.find(s).unwrap_or_else(|| panic!("{s} missing: {read_secret}"))).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "the buffer is wiped after it is read: {read_secret}");
    // No way out between the read and the wipe, and the result is the read's, returned after it.
    let between = &read_secret[at[0]..at[2]];
    assert!(!between.contains("return") && !between.contains('?'), "{between}");
    assert!(read_secret.trim_end().trim_end_matches('}').trim_end().ends_with("secret"), "{read_secret}");
    // The only capture of the password is that one: the others cannot be given the field.
    assert_eq!(nm.matches("SECRET_LIMITS)").count(), 1, "{nm}");
    assert!(body(nm, "fn secret_of(").contains("secret.push(c)"));
}

/// The card's turn is asked once the network was read: a refusal and a failure show, a card waiting
/// its turn holds nothing the user must not see.
#[test]
fn the_turn_is_asked_after_the_secret() {
    let files = qr_files();
    let run = body(file(&files, "alpheus-wifi-qr/card/qr/app.rs"), "pub fn run(");
    let at = |needle: &str| run.find(needle).unwrap_or_else(|| panic!("{needle} missing: {run}"));
    assert!(at("nm::read(") < at("shell::connect(") && at("shell::connect(") < at("ask_turn("), "{run}");
}

#[test]
fn the_close_timer_is_armed_once() {
    let files = qr_files();
    let app = file(&files, "alpheus-wifi-qr/card/qr/app.rs");
    assert_eq!(app.matches("Timer::from_duration(CLOSE_AFTER)").count(), 1, "{app}");
    for (name, code) in files.iter().filter(|(f, _)| f.starts_with("alpheus-wifi-qr/")) {
        assert_eq!(code.matches("Timer::").count(), usize::from(name.ends_with("/card/qr/app.rs")), "{name}");
        assert!(!code.contains("thread::spawn"), "{name} starts a thread");
    }
}

/// The close timer starts with the program, before the card's turn is asked: a card kept waiting
/// behind another one still holds the password, and must go after the same two minutes.
#[test]
fn the_close_timer_starts_before_the_wait() {
    let files = qr_files();
    let app = file(&files, "alpheus-wifi-qr/card/qr/app.rs");
    let run = body(app, "pub fn run(");
    let at = |needle: &str| run.find(needle).unwrap_or_else(|| panic!("{needle} missing: {run}"));
    assert!(at("arm_close(") < at("ask_turn("), "{run}");
    assert!(!body(app, "fn begin(").contains("Timer::"), "begin re-arms the timer");
}

/// The driver wipes the password text when it goes: dropping it cannot be observed (the strings are
/// freed), so the `Drop` impl is pinned to call `wipe`.
#[test]
fn the_driver_wipes_on_drop() {
    let files = qr_files();
    let app = file(&files, "alpheus-wifi-qr/card/qr/mod.rs");
    let drop = body(app, "impl Drop for Qr {");
    assert!(drop.contains("self.wipe()"), "{drop}");
}
