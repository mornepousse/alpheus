//! F4: `docs/decisions.md` names tests that exist, carries no replaced entry, and refers to
//! titles that are headings.

use super::helpers::{files_with, root};
use std::collections::HashSet;

/// Every identifier that follows an `fn` keyword in the code of `sources` (comments left out).
pub fn fn_names(sources: &[String]) -> HashSet<String> {
    let mut out = HashSet::new();
    for s in sources {
        let code = super::code::without_comments(s);
        let b = code.as_bytes();
        let mut from = 0;
        while let Some(p) = code[from..].find("fn ") {
            let at = from + p;
            from = at + 3;
            if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
                continue;
            }
            let name: String = code[from..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                out.insert(name);
            }
        }
    }
    out
}

/// The backticked names of a `Source:` line that look like a test: the last `::` segment, plain
/// snake case with at least two underscores. A struct field, a constant, a kernel symbol, a hash or
/// a path is not one, and is never checked (so none needs a pass).
pub fn test_names(source_line: &str) -> Vec<String> {
    source_line
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|t| t.rsplit("::").next().unwrap_or(t))
        .filter(|n| n.starts_with(|c: char| c.is_ascii_lowercase()))
        .filter(|n| n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .filter(|n| n.matches('_').count() >= 2)
        .map(str::to_string)
        .collect()
}

/// The entries of a decisions file: `(title, body)` of each `### ` section outside code fences.
fn entries(doc: &str) -> Vec<(&str, String)> {
    let mut out: Vec<(&str, String)> = Vec::new();
    let mut fenced = false;
    for line in doc.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        if let Some(title) = line.strip_prefix("### ") {
            out.push((title.trim(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// A text with the targets of its Markdown links (`](…)`) removed.
fn without_link_targets(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(p) = rest.find("](") {
        out.push_str(&rest[..p + 1]);
        let after = &rest[p + 2..];
        rest = after.find(')').map_or("", |c| &after[c + 1..]);
    }
    out.push_str(rest);
    out
}

/// The paragraphs of an entry body (runs of lines between blank ones), each on one line with its
/// whitespace folded.
fn paragraphs(body: &str) -> Vec<String> {
    body.split("\n\n").map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect()
}

/// What introduces a quoted title as a cross-reference (matched without regard to case), and the
/// file whose headings it names: `see "…"`, `rule of "…"`, `entry "…"`, `those of "…"`,
/// `follow(s) "…"`, a parenthesised `("Title with spaces"`, or `docs/measurements.md`, `"…"`.
const LEADS: [(&str, bool); 8] = [
    ("see \"", false),
    ("rule of \"", false),
    ("entry \"", false),
    ("those of \"", false),
    ("follow \"", false),
    ("follows \"", false),
    ("(\"", false),
    ("measurements.md`, \"", true),
];

/// The quoted titles a paragraph refers to, each with whether it names a measurements heading.
fn title_references(paragraph: &str) -> Vec<(String, bool)> {
    let lower = paragraph.to_ascii_lowercase();
    let mut out = Vec::new();
    for (lead, in_measurements) in LEADS {
        let mut from = 0;
        while let Some(p) = lower[from..].find(lead) {
            let start = from + p + lead.len();
            let Some(end) = paragraph[start..].find('"') else { break };
            let title = &paragraph[start..start + end];
            // A parenthesis also opens a call (`f("org.x.Y", 0)`): a title starts a capital and has spaces.
            if lead != "(\"" || (title.starts_with(|c: char| c.is_uppercase()) && title.contains(' ')) {
                out.push((title.to_string(), in_measurements));
            }
            from = start + end;
        }
    }
    out
}

/// Every title reference of the file's entries, in the paragraphs that are not a `Source:` one
/// (a Source line quotes specs and notes, not entries).
pub fn references(decisions: &str) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    for (title, body) in entries(decisions) {
        for p in paragraphs(&body).iter().filter(|p| !p.contains("Source:")) {
            out.extend(title_references(p).into_iter().map(|(t, m)| (title.to_string(), t, m)));
        }
    }
    out
}

/// What is wrong with a decisions file: `(entry, what)`.
pub fn faults(decisions: &str, history: &str, measurements: &str, fns: &HashSet<String>) -> Vec<(String, String)> {
    let headings: HashSet<&str> = entries(decisions).into_iter().chain(entries(history)).map(|(title, _)| title).collect();
    let measured: HashSet<&str> = measurements.lines().filter_map(|l| l.trim_start_matches('#').strip_prefix(' ')).collect();
    let mut out = Vec::new();
    for (title, body) in entries(decisions) {
        let say = |what: String| (title.to_string(), what);
        for p in paragraphs(&body).iter().filter(|p| p.contains("Source:")) {
            for name in test_names(p) {
                if !fns.contains(&name) {
                    out.push(say(format!("Source names `{name}`, which is no fn of the tree")));
                }
            }
        }
        if without_link_targets(&body).to_lowercase().contains("superseded") {
            out.push(say("the entry says it is superseded: it moves to history/decisions-superseded.md".into()));
        }
    }
    for (entry, t, in_measurements) in references(decisions) {
        let known = if in_measurements { measured.contains(t.as_str()) } else { headings.contains(t.as_str()) };
        if !known {
            out.push((entry, format!("refers to \"{t}\", which is no heading")));
        }
    }
    out
}

/// How many title references `docs/decisions.md` holds today. A reference the rule stops seeing
/// (a lead-in lost, a paragraph skipped) lowers it; a new one raises it, and the number is updated
/// with the entry that adds it.
const REFERENCES: usize = 13;

#[test]
fn decisions_stay_current() {
    let root = root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let sources: Vec<String> = files_with(&root.join("crates"), "rs").iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
    let fns = fn_names(&sources);
    assert!(fns.len() > 1000, "the tree's fns were not found ({})", fns.len());
    let found = faults(&read("docs/decisions.md"), &read("docs/history/decisions-superseded.md"), &read("docs/measurements.md"), &fns);
    assert_eq!(references(&read("docs/decisions.md")).len(), REFERENCES, "the title references the rule reads changed");
    assert!(found.is_empty(), "decisions.md is out of date: {found:#?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fns(l: &[&str]) -> HashSet<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_test_like_names_are_read() {
        let line = "Source: tests `a_b_c`, `Bt::toggle`, `power_after_unblock` (`x/tests.rs`) `RECENT_CLOSE_WINDOW` `quick::the_radio_rows`, `a42b66b9`, `get_residency`";
        assert_eq!(test_names(line), ["a_b_c", "power_after_unblock", "the_radio_rows"]);
    }

    #[test]
    fn fns_are_read_from_code_and_not_from_comments() {
        let names = fn_names(&["// fn in_a_comment() {}\npub fn real_one() {}\nlet s = x.fn_ptr; async fn two(){}".into()]);
        assert!(names.contains("real_one") && names.contains("two"));
        assert!(!names.contains("in_a_comment") && !names.contains("ptr"));
    }

    const DOC: &str = "# D\n\n```\n### a template\nSource: `x_y_z`\n```\n\n### One\n\nSee [h](history/decisions-superseded.md).\n\nDate: 1 · Source: test `real_test_name`; see \"Two\nbody\"\n\n### Two body\n\ntext\n";

    #[test]
    fn a_clean_file_has_no_fault_and_a_template_is_not_an_entry() {
        assert_eq!(faults(DOC, "", "", &fns(&["real_test_name"])), []);
    }

    #[test]
    fn a_missing_test_a_replaced_entry_and_a_dead_title_are_found() {
        let doc = format!("{DOC}\n### Three\n\nA Superseded note; rule of \"Nowhere at all\".\n\nSource: `gone_test_name`\n");
        let found = faults(&doc, "", "", &fns(&["real_test_name"]));
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.iter().all(|(t, _)| t == "Three"));
    }

    #[test]
    fn a_title_may_resolve_in_the_history() {
        let doc = "### A\n\nsee \"Old one\"\n";
        assert_eq!(faults(doc, "### Old one\n", "", &fns(&[])), []);
        assert_eq!(faults(doc, "", "", &fns(&[])).len(), 1);
    }

    #[test]
    fn a_source_paragraph_is_read_to_its_blank_line() {
        let doc =
            "### A\n\nDate: 1 · Source: tests `first_one_here`,\n`second_one_gone` and\n`third_one_here`\n\nbody `not_a_source_name`\n";
        let found = faults(doc, "", "", &fns(&["first_one_here", "third_one_here"]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("second_one_gone"));
    }

    #[test]
    fn every_lead_in_makes_a_reference_and_the_case_does_not_matter() {
        let doc = "### A\n\nSee \"T1\", the rule of \"T2\", an entry \"T3\", those of \"T4\", (\"Title five\") and it\nfollows \"T6\"; follow \"T7\"; `docs/measurements.md`, \"M1\". A \"quoted\" word, ports of \"X\".\n\nSource: spec (\"S1\") and see \"S2\"\n";
        let got: Vec<String> = references(doc).into_iter().map(|(_, t, _)| t).collect();
        let mut sorted = got.clone();
        sorted.sort();
        assert_eq!(sorted, ["M1", "T1", "T2", "T3", "T4", "T6", "T7", "Title five"]);
        let found = faults(doc, "", "# M\n### M1\n", &fns(&[]));
        assert_eq!(found.len(), 7, "{found:?}");
    }
}
