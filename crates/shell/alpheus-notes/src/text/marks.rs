//! The marks of a pad's line: which one it carries and where its checkbox sits, read from the text.
//!
//! Never: panic, log, or slice a string by range (only `str::get`).
//! See: docs/features/notes.md

use crate::text::box_at::box_of;
use std::ops::Range;

/// What a logical line is styled as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Plain,
    Heading,
    SubHeading,
    MinorHeading,
    Quote,
    Rule,
    Comment,
    Alert,
    Done,
}

/// The mark of one logical line: a ticked box is Done; else, after the spaces and an unticked box,
/// `# ` / `## ` / `### ` are headings, `> ` is Quote, `---` / `***` is Rule, `// ` or `/ ` Comment,
/// `! ` Alert; else Plain.
pub fn mark_of(line: &str) -> Mark {
    let mut rest = line.trim_start_matches(' ');
    if let Some(b) = box_of(line) {
        if b.ticked {
            return Mark::Done;
        }
        rest = rest.get(4..).unwrap_or("").trim_start_matches(' ');
    }
    if rest.starts_with("# ") {
        Mark::Heading
    } else if rest.starts_with("## ") {
        Mark::SubHeading
    } else if rest.starts_with("### ") {
        Mark::MinorHeading
    } else if rest.starts_with("> ") {
        Mark::Quote
    } else if is_rule(rest) {
        Mark::Rule
    } else if rest.starts_with("// ") || rest.starts_with("/ ") {
        Mark::Comment
    } else if rest.starts_with("! ") {
        Mark::Alert
    } else {
        Mark::Plain
    }
}

/// Three or more `-` or `*` alone on the line (trailing spaces allowed).
fn is_rule(rest: &str) -> bool {
    let trimmed = rest.trim_end_matches(' ');
    trimmed.len() >= 3 && (trimmed.bytes().all(|b| b == b'-') || trimmed.bytes().all(|b| b == b'*'))
}

/// The logical line holding byte `at` of `text`, as a byte range (no `\n`); `at` past the end is
/// the last line.
pub fn line_around(text: &str, at: usize) -> Range<usize> {
    let bytes = text.as_bytes();
    let at = at.min(bytes.len());
    let start = bytes.get(..at).and_then(|head| head.iter().rposition(|&b| b == b'\n')).map_or(0, |i| i + 1);
    let end = bytes.get(at..).and_then(|tail| tail.iter().position(|&b| b == b'\n')).map_or(bytes.len(), |i| at + i);
    start..end
}
