//! The words guard: one word for each thing in what the three crates draw, and the doc counts that
//! must follow the code. Separate from `guardrails.rs`, which sits at its ceiling.

use std::path::Path;

#[path = "support/code.rs"]
mod code;
#[path = "support/files.rs"]
mod files;

/// The production string literals of `text`, each with its line's trimmed text: the comments and
/// the test items are gone, a plain or raw string is one literal, a char literal is skipped.
fn literals(text: &str) -> Vec<(String, String)> {
    let src = code::production_code_without_comments(text);
    let chars: Vec<char> = src.chars().collect();
    let line_of = |at: usize| {
        let start = chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |p| p + 1);
        let end = chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |p| at + p);
        chars[start..end].iter().collect::<String>().trim().to_string()
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\'' if chars.get(i + 1) == Some(&'\\') => i += 4 + chars[i + 3..].iter().position(|c| *c == '\'').unwrap_or(0),
            '\'' if chars.get(i + 2) == Some(&'\'') => i += 3,
            '"' => {
                let hashes = chars[..i].iter().rev().take_while(|c| **c == '#').count();
                let raw = i > hashes && chars[i - hashes - 1] == 'r' && code::raw_string_opens(&chars, i - hashes - 1);
                let hashes = if raw { hashes } else { 0 };
                let start = i + 1;
                let mut j = start;
                loop {
                    match chars.get(j) {
                        None => break,
                        Some('\\') if !raw => j += 2,
                        Some('"') if (1..=hashes).all(|h| chars.get(j + h) == Some(&'#')) => break,
                        _ => j += 1,
                    }
                }
                let end = j.min(chars.len());
                out.push((chars[start..end].iter().collect(), line_of(i)));
                i = end + 1 + hashes;
            }
            _ => i += 1,
        }
    }
    out
}

/// The `src` files of the three crates a guard reads: no test file, no test folder.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    ["alpheus-daemon", "alpheus-center", "alpheus-common"]
        .iter()
        .flat_map(|c| files::files_under(&root.join(c).join("src")))
        .filter(|(p, _)| {
            let name = p.file_name().unwrap().to_string_lossy();
            let in_tests = p.components().any(|c| c.as_os_str() == "tests");
            !in_tests && name != "tests.rs" && !name.ends_with("_tests.rs")
        })
        .map(|(p, t)| (p.to_string_lossy().replace('\\', "/"), t))
        .collect()
}

/// The words a literal may not hold, as `(what it is, how it is found)`.
fn broken_words(lit: &str) -> Option<&'static str> {
    let holds: [(&str, &str); 3] = [("Shut down", "Shut down"), ("Shutdown", "Shutdown"), ("Restart the computer", "Restart the computer")];
    for (name, word) in holds {
        if lit.contains(word) {
            return Some(name);
        }
    }
    if lit.contains("Energy profile") {
        return Some("Energy profile");
    }
    match lit {
        "BT" => Some("\"BT\""),
        "Diag" => Some("\"Diag\""),
        _ if lit.trim_end().ends_with("failed.") => Some("a notice body ending in `failed.`"),
        _ => None,
    }
}

/// The classic tab bar's short fallback titles (`Tab::short_title`, owner-approved, used under about
/// 91 columns) are the only places `"BT"` and `"Diag"` are drawn: a file's tail and the line.
const ALLOWED: [(&str, &str); 2] = [
    ("alpheus-center/src/app/action.rs", "Tab::Bluetooth => \"BT\","),
    ("alpheus-center/src/app/action.rs", "Tab::Diagnostics => \"Diag\","),
];

fn offenders(files: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, text) in files {
        for (lit, line) in literals(text) {
            if let Some(word) = broken_words(&lit)
                && !ALLOWED.iter().any(|(f, l)| path.ends_with(f) && line == *l)
            {
                out.push(format!("{path}: {word}: {line}"));
            }
        }
    }
    out
}

/// Each thing has one word on screen: the power off and restart rows say `Power off` and `Reboot`,
/// the profile is the `Power profile`, the tabs are named in full, a failure notice says what failed
/// and then what to do. `"BT"` and `"Diag"` live only in `Tab::short_title`.
#[test]
fn ui_strings_use_one_word_each() {
    let bad = offenders(&sources());
    assert!(bad.is_empty(), "words that were retired came back:\n{}", bad.join("\n"));
}

#[test]
fn the_guard_reads_literals_and_only_them() {
    let f = |t: &str| vec![("alpheus-x/src/a.rs".to_string(), t.to_string())];
    assert_eq!(offenders(&f("fn a() -> &'static str { \"Energy profile\" }")).len(), 1);
    assert_eq!(offenders(&f("fn a() { let _ = r#\"Shut down now\"#; }")).len(), 1);
    assert_eq!(offenders(&f("fn a() { let _ = \"x\\\"y\"; let _ = \"Restart the computer\"; }")).len(), 1);
    assert_eq!(offenders(&f("fn a() { notice(\"Wi-Fi failed.\"); }")).len(), 1);
    // A comment, a test item, an id, a bigger word and the char `'"'` are not UI strings.
    assert!(offenders(&f("// Energy profile\nfn a() { let _ = \"shutdown\"; let _ = \"BTX\"; let _ = '\"'; }")).is_empty());
    assert!(offenders(&f("#[cfg(test)]\nmod tests { fn a() { let _ = \"Shutdown\"; } }")).is_empty());
}

/// `tools-menu.md` says how many built-ins the table holds: that is `BUILTINS.len()`.
#[test]
fn tools_menu_doc_counts_the_builtins() {
    use alpheus_daemon::features::launcher::tools::catalog::BUILTINS;
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/features/tools-menu.md")).unwrap();
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    let after = flat.split("the table of the ").nth(1).expect("the doc names the table's size");
    let (n, rest) = after.split_once(' ').unwrap();
    assert!(rest.starts_with("built-ins (`BUILTINS`)"), "the count sits before `built-ins (`BUILTINS`)`");
    assert_eq!(n.parse::<usize>().unwrap(), BUILTINS.len(), "docs/features/tools-menu.md counts the built-ins");
}
