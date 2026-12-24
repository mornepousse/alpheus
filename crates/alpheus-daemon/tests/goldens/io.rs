//! What the golden tests share (harness §3): where the goldens live, the record switch, the
//! placeholders and the line diff. A judge file: `crates/alpheus-arch/golden/` is the judge's.

#![allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// `crates/alpheus-arch/golden/`.
pub fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-arch/golden")
}

/// Record, never replay: only with `ALPHEUS_GOLDEN=record` and `ALPHEUS_ORCHESTRATOR=1` (harness §3.1).
pub fn recording() -> bool {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    match var("ALPHEUS_GOLDEN").as_str() {
        "record" => {
            assert_eq!(var("ALPHEUS_ORCHESTRATOR"), "1", "ALPHEUS_GOLDEN=record is the orchestrator's alone");
            true
        }
        _ => false,
    }
}

/// `bytes` as one line: `\n`, `\t`, `\\` and other control bytes escaped, then the temporary
/// `runtime` as `<tmp>`, the test's `pid` as `<pid>` and the user's id as `<uid>`.
pub fn normalise(bytes: &[u8], runtime: &Path, pid: u32) -> String {
    let mut text = String::new();
    for c in String::from_utf8_lossy(bytes).chars() {
        match c {
            '\n' => text.push_str("\\n"),
            '\t' => text.push_str("\\t"),
            '\\' => text.push_str("\\\\"),
            c if c.is_control() => _ = write!(text, "\\x{:02x}", c as u32),
            c => text.push(c),
        }
    }
    // SAFETY: getuid(2) has no failure mode.
    let uid = unsafe { libc::getuid() };
    let text = text.replace(&runtime.display().to_string(), "<tmp>");
    let text = replace_number(&text, &format!("/run/user/{uid}"), "/run/user/<uid>");
    replace_number(&text, &pid.to_string(), "<pid>")
}

/// `from` replaced by `to` where it is not part of a longer number.
fn replace_number(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(from) {
        let before = rest[..at].chars().next_back().is_some_and(|c| c.is_ascii_digit());
        let after = rest[at + from.len()..].chars().next().is_some_and(|c| c.is_ascii_digit());
        out.push_str(&rest[..at]);
        out.push_str(if before || after { from } else { to });
        rest = &rest[at + from.len()..];
    }
    out.push_str(rest);
    out
}

/// A sized reply's header (`settings 123\n…`) whose body holds a placeholder: the length depends
/// on the temporary path, so it becomes `<len>`.
pub fn sized_len(line: &str) -> String {
    let Some((head, body)) = line.split_once("\\n") else { return line.to_string() };
    let placeholder = ["<tmp>", "<pid>", "<uid>", "<time>"].iter().any(|p| body.contains(p));
    match head.rsplit_once(' ') {
        Some((kind, n)) if placeholder && n.bytes().all(|b| b.is_ascii_digit()) => format!("{kind} <len>\\n{body}"),
        _ => line.to_string(),
    }
}

/// The lines of `want` and `got` that differ, numbered, or None when they are equal.
pub fn diff(name: &str, want: &str, got: &str) -> Option<String> {
    if want == got {
        return None;
    }
    let (w, g): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
    let mut out = format!("{name} differs from its golden:\n");
    for k in 0..w.len().max(g.len()) {
        let (a, b) = (w.get(k).copied().unwrap_or("<none>"), g.get(k).copied().unwrap_or("<none>"));
        if a != b {
            let _ = write!(out, "  line {}:\n    golden {a}\n    now    {b}\n", k + 1);
        }
    }
    Some(out)
}

/// Writes `text` to `golden/<name>` (recording) or diffs against it (replay).
pub fn record_or_compare(name: &str, text: &str) -> Option<String> {
    let path = golden_dir().join(name);
    if recording() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return None;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("golden/{name}: {e}"));
    diff(name, &want, text)
}
