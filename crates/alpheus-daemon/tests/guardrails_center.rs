//! The managed control-center window's guardrails: its files log fixed words only (the eight
//! below), never a command, tool, tab, path or token, and signal nothing but the terminal the
//! daemon started, through its handle. Separate from `guardrails.rs`, which sits at its ceiling.

use std::path::Path;

#[path = "support/files.rs"]
mod files;
use files::files_under;

/// Every line `src/center/` may write.
const WORDS: [&str; 8] = [
    "center: opened",
    "center: focused",
    "center: closed",
    "center: ended",
    "center: busy",
    "center: switch not delivered",
    "center: terminal not started",
    "center: not watched",
];

/// The production code of every file of `src/center/` (its tests dropped, comment lines blanked),
/// with the file's name.
fn center_code() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/center");
    files_under(&dir)
        .into_iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs"))
        .map(|(p, t)| {
            let prod = t.split("#[cfg(test)]").next().unwrap_or("");
            let code: Vec<&str> = prod.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            (p.file_name().unwrap().to_string_lossy().into_owned(), code.join("\n"))
        })
        .collect()
}

/// The text between the parentheses of each `log(` call, balanced.
fn log_args(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("log(") {
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let (mut depth, mut end) = (0u32, code.len());
        for (i, c) in code[at + 3..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = at + 3 + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(code[at + 4..end].trim().to_string());
    }
    out
}

#[test]
fn center_logs_only_fixed_words() {
    let mut seen = Vec::new();
    for (name, code) in center_code() {
        for arg in log_args(&code) {
            let word = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"'));
            assert!(word.is_some_and(|w| WORDS.contains(&w)), "a log call in {name} that is not one of the fixed words: log({arg})");
            seen.push(arg);
        }
        for p in ["eprintln!(", "println!(", "dbg!(", "log::write(", ".unwrap()", ".expect(", "panic!("] {
            assert!(!code.contains(p), "{p} in center/{name}");
        }
    }
    for w in WORDS {
        assert!(seen.iter().any(|a| a.trim_matches('"') == w), "the word {w:?} is never logged: drop it from the list");
    }
}

/// The window is ended by its handle only: SIGTERM to the child's own group through
/// `Watched::terminate`, in `run.rs`; no signal call, pattern or `/proc` read of its own.
#[test]
fn center_signals_only_the_terminal_it_started() {
    let mut terminates = Vec::new();
    for (name, code) in center_code() {
        for p in [
            "kill(",
            "killpg",
            "SIGTERM",
            "SIGKILL",
            "SIGINT",
            "libc::",
            "pkill",
            "killall",
            "pgrep",
            "pidof",
            "/proc",
            "Command::new",
            ".interrupt()",
        ] {
            assert!(!code.contains(p), "{p} in center/{name}");
        }
        for _ in code.matches(".terminate()") {
            terminates.push(name.clone());
        }
    }
    assert_eq!(terminates, ["run.rs"], "one close, on our own child's handle");
}
