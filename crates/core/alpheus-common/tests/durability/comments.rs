//! F1: no comment cites a plan or a spec, or narrates history.

use super::helpers::{comments, files_with, root};

/// The vocabulary of yesterday, lowercase. A phrase is found at a word boundary: the narration
/// words are whole words (a comment that says "refused to" is not narration, nor "arenas before").
/// Neither `no longer` nor a bare "used to" is here: about seventy comments use the first for
/// runtime state ("no longer connected") and the second for a purpose ("used to check"); only the
/// forms that tell a past habit are.
const PHRASES: [&str; 13] = [
    "plan decision",
    "plan's decision",
    "plan bound",
    "plan's bound",
    "plan task",
    "plan's task",
    "plan, decision",
    "spec §",
    "spec acceptance",
    "spec \"",
    "this delivery",
    "renamed from",
    "now removed",
];

/// What a comment text cites or narrates, if anything: the matched phrase.
pub fn finding(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    for archive in ["docs/history/superpowers/", "docs/superpowers/"] {
        if t.contains(archive) {
            return Some(archive.to_string());
        }
    }
    for phrase in PHRASES {
        if has_word(&t, phrase, |_| true) {
            return Some(phrase.to_string());
        }
    }
    for word in ["task ", "lot "] {
        if has_word(&t, word, |rest| rest.starts_with(|c: char| c.is_ascii_digit())) {
            return Some(format!("{word}N"));
        }
    }
    for word in ["used to be", "used to have", "it used to", "that used to", "which used to", "as before"] {
        if has_word(&t, word, |_| true) {
            return Some(word.to_string());
        }
    }
    None
}

/// Whether `needle` is in `hay` starting at a word boundary, and the text after it satisfies
/// `after`; a needle that ends in a letter also ends at a word boundary.
fn has_word(hay: &str, needle: &str, after: impl Fn(&str) -> bool) -> bool {
    let word_char = |c: char| c.is_alphanumeric() || c == '_';
    hay.match_indices(needle).any(|(p, _)| {
        let before_ok = !hay[..p].chars().next_back().is_some_and(word_char);
        let rest = &hay[p + needle.len()..];
        let end_ok = !needle.ends_with(word_char) || !rest.starts_with(word_char);
        before_ok && end_ok && after(rest)
    })
}

/// Every finding of one source: the line where the comment block starts and what matched. A block
/// is the run of comment lines on consecutive lines, joined with the markers dropped, so a
/// citation split over two `///` lines is one.
pub fn findings(source: &str) -> Vec<(usize, String)> {
    let mut blocks: Vec<(usize, String)> = Vec::new();
    let mut last = 0;
    for (line, text) in comments(source) {
        let body = text.trim_start().trim_start_matches(['/', '!', '*']).trim_end_matches(['*', '/']).trim();
        match blocks.last_mut() {
            Some((_, joined)) if line == last + 1 => {
                joined.push(' ');
                joined.push_str(body);
            }
            _ => blocks.push((line, body.to_string())),
        }
        last = line;
    }
    blocks.into_iter().filter_map(|(line, text)| finding(&text).map(|f| (line, f))).collect()
}

#[test]
fn no_comment_cites_plans_or_narrates_history() {
    let root = root();
    let mut found = Vec::new();
    let mut read = 0;
    for f in files_with(&root.join("crates"), "rs") {
        read += 1;
        let source = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (line, what) in findings(&source) {
            found.push(format!("{}:{line}: {what}", f.strip_prefix(&root).unwrap_or(&f).display()));
        }
    }
    assert!(read > 300, "the sources were not found ({read})");
    assert!(
        found.is_empty(),
        "a comment states today's reason, in a feature page or docs/decisions.md, never a plan, a task or a past form:\n{}",
        found.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_is_found() {
        for (source, what) in [
            ("// Task 3 wires it\n", "task N"),
            ("// lot 8: the rest\n", "lot N"),
            ("/// Spec § 1: the card\n", "spec §"),
            ("// (plan, Decision 4)\n", "plan, decision"),
            ("// the plan's Decision 4 says so\n", "plan's decision"),
            ("// see the spec \"Lock\" section\n", "spec \""),
            ("// spec Acceptance 2\n", "spec acceptance"),
            ("// this delivery drops it\n", "this delivery"),
            ("// Renamed from `old`\n", "renamed from"),
            ("// now removed\n", "now removed"),
            ("// See docs/superpowers/specs/x.md\n", "docs/superpowers/"),
            ("// See docs/history/superpowers/specs/x.md\n", "docs/history/superpowers/"),
            ("// it used to send two\n", "it used to"),
            ("// as before, but wider\n", "as before"),
        ] {
            let got = findings(source);
            assert_eq!(got.len(), 1, "{source:?}: {got:?}");
            assert_eq!(got[0].1, what, "{source:?}");
        }
    }

    #[test]
    fn a_citation_split_over_two_lines_is_found() {
        assert_eq!(findings("/// Written for the plan's\n/// Decision 4.\nfn f() {}\n"), vec![(1, "plan's decision".to_string())]);
        assert_eq!(findings("// the spec §\n// 3 says\n").len(), 1);
    }

    #[test]
    fn a_blank_line_ends_a_block() {
        assert!(findings("// the plan's\n\n// Decision 4\n").is_empty());
    }

    #[test]
    fn today_s_comments_pass() {
        for source in [
            "// the connection is no longer open\n",
            "// refused to start, arenas before it\n",
            "// the lock is used to check a task\n",
            "// one lot of 8, a task list\n",
            "// the Desktop Entry spec says so\n",
            "let s = \"// Task 3\";\n",
            "let s = r#\"// Lot 4\"#;\n",
            "// subtask 3 and a plot 4\n",
        ] {
            assert!(findings(source).is_empty(), "{source:?}: {:?}", findings(source));
        }
    }
}
