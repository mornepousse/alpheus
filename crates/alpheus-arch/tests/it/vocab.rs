//! The vocab checks (split-in-place §a.4). `alpheus-vocab` is a hub: every crate above it names it,
//! so what it offers only changes in a reviewed diff. `vocab_api_is_snapshotted` holds every public
//! line of its sources (items, fields, the variants of its enums, `impl` heads) in the `insta`
//! snapshot `vocab.api`; `vocab_is_data` holds it to data: exactly the files of `FILES`, no `fn`
//! body over five lines. Changing the snapshot or the list is a judge commit.

use std::fmt::Write as _;
use std::path::Path;

use crate::source::{closing_brace, mask, read, root, rust_files};

/// The crate's files, by their path under `src/`: one public type a file, in a folder by subject.
/// A file comes or goes in a judge commit, as the snapshot changes.
const FILES: &[&str] = &[
    "lib.rs",
    "media/control.rs",
    "media/media_view.rs",
    "media/mod.rs",
    "notify/action.rs",
    "notify/incoming.rs",
    "notify/mod.rs",
    "notify/notify_view.rs",
    "notify/urgency.rs",
    "popup/anchor.rs",
    "popup/mod.rs",
    "popup/module_popup.rs",
    "popup/overlay_kind.rs",
    "popup/placement.rs",
    "popup/popup_kind.rs",
    "power/battery.rs",
    "power/charge.rs",
    "power/charge_limit.rs",
    "power/mod.rs",
    "power/peripheral.rs",
    "power/peripheral_kind.rs",
    "power/power_state.rs",
    "privacy/capture.rs",
    "privacy/indicator.rs",
    "privacy/mod.rs",
    "quick/failed_shown.rs",
    "quick/focus.rs",
    "quick/mod.rs",
    "quick/night_row.rs",
    "quick/source.rs",
    "shield/mod.rs",
    "shield/quick_out.rs",
    "shield/shield_ask.rs",
    "shield/shield_view.rs",
    "shield/usb_device.rs",
    "timer/chip_look.rs",
    "timer/mod.rs",
    "timer/timer_chip.rs",
];
/// A `fn` body's lines at most, the lines of its braces left out: an accessor, never a rule.
const MAX_BODY: usize = 5;

/// The sources of `alpheus-vocab`: (path under `src/`, text), sorted.
fn vocab_files() -> Vec<(String, String)> {
    let src = root().join("crates/alpheus-vocab/src");
    rust_files(&src).iter().map(|p| (rel(p, &src), read(p))).collect()
}

fn rel(p: &Path, src: &Path) -> String {
    p.strip_prefix(src).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The public lines of one source, comments gone: a line that opens with `pub ` (an item, a field,
/// a re-export), an `impl` head, and each variant of a `pub enum` (a variant carries no `pub`, and
/// it is as public as its enum). A head loses its opening brace.
fn public_lines(src: &str) -> Vec<String> {
    let code = mask(src).code;
    let mut out = Vec::new();
    let mut in_enum = false;
    for line in code.lines() {
        let t = line.trim();
        let head = t.strip_suffix('{').map_or(t, str::trim_end);
        if in_enum {
            match t {
                "}" if !line.starts_with(' ') => in_enum = false,
                "" | "}" | "}," => {}
                _ if t.starts_with("#[") => {}
                _ => out.push(format!("    {t}")),
            }
        } else if t.starts_with("pub ") || t.starts_with("impl ") || t.starts_with("impl<") {
            in_enum = t.starts_with("pub enum ") && t.ends_with('{');
            out.push(head.to_string());
        }
    }
    out
}

/// The whole crate's public lines, each file under its path.
fn public_api(files: &[(String, String)]) -> String {
    let mut out = String::new();
    for (path, text) in files {
        let _ = writeln!(out, "# {path}");
        for line in public_lines(text) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

/// Every `fn` of a source whose body is longer than `MAX_BODY` lines: (name, lines).
fn long_bodies(src: &str) -> Vec<(String, usize)> {
    let code = mask(src).code;
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = code[at..].find("fn ") {
        let start = at + found;
        at = start + 3;
        if start > 0 && code.as_bytes()[start - 1].is_ascii_alphanumeric() {
            continue;
        }
        let name: String = code[at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        // A declaration without a body (a trait's) ends at its `;` first.
        let (Some(open), semi) = (code[at..].find('{'), code[at..].find(';')) else { continue };
        if semi.is_some_and(|s| s < open) {
            continue;
        }
        let Some(close) = closing_brace(&code, at + open) else { continue };
        let lines = code[at + open..close].matches('\n').count().saturating_sub(1);
        if lines > MAX_BODY {
            out.push((name, lines));
        }
    }
    out
}

/// What `vocab_is_data` refuses in these files: one message each.
fn not_data(files: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, _) in files.iter().filter(|(path, _)| !FILES.contains(&path.as_str())) {
        out.push(format!("alpheus-vocab/src/{path} is not in FILES: a type that needs a new file belongs to its reader"));
    }
    for listed in FILES.iter().filter(|listed| !files.iter().any(|(path, _)| path == *listed)) {
        out.push(format!("alpheus-vocab/src/{listed} is in FILES and gone"));
    }
    for (path, text) in files {
        for (name, lines) in long_bodies(text) {
            out.push(format!("{path}: fn {name} is {lines} lines, over {MAX_BODY}: logic goes to its caller's crate"));
        }
    }
    out
}

#[test]
fn vocab_api_is_snapshotted() {
    let files = vocab_files();
    assert!(!files.is_empty(), "alpheus-vocab's sources were not read");
    insta::assert_snapshot!("vocab.api", public_api(&files));
}

#[test]
fn vocab_is_data() {
    assert_eq!(not_data(&vocab_files()), Vec::<String>::new());
}

#[test]
fn the_vocab_checks_bite() {
    let data = "/// A view.\npub struct V {\n    pub a: u8,\n    b: u8,\n}\n\nimpl V {\n    pub fn a(&self) -> u8 {\n        self.a\n    }\n}\n\npub enum E {\n    /// One.\n    One,\n    Two(u8),\n}\n\npub trait T {\n    fn t(&self);\n}\n";
    assert_eq!(
        public_lines(data),
        ["pub struct V", "pub a: u8,", "impl V", "pub fn a(&self) -> u8", "pub enum E", "    One,", "    Two(u8),", "pub trait T"],
        "a private field and a comment are not public lines; a variant is"
    );
    let file = |text: &str| -> Vec<(String, String)> {
        FILES.iter().map(|f| (f.to_string(), if *f == "lib.rs" { text.to_string() } else { String::new() })).collect()
    };
    assert_eq!(not_data(&file(data)), Vec::<String>::new(), "an accessor and a bodiless declaration are data");
    let rule = "pub fn decide(a: u8) -> u8 {\n    let b = a + 1;\n    let c = b + 1;\n    let d = c + 1;\n    let e = d + 1;\n    let f = e + 1;\n    f\n}\n";
    assert_eq!(not_data(&file(rule)).len(), 1, "a six-line body is logic");
    let mut extra = file("");
    extra.push(("power/extra.rs".to_string(), String::new()));
    assert_eq!(not_data(&extra).len(), 1, "a file the list does not name");
    let gone: Vec<(String, String)> = file("").into_iter().filter(|(path, _)| path != "power/charge.rs").collect();
    assert_eq!(not_data(&gone).len(), 1, "a listed file gone");
}
