//! A function, file, folder, struct, enum or trait named for what it is not: `helper`, `utils`, `misc`, `stuff`, `tmp`, a
//! leading `do_`. A name is split at `_` and each word is looked up in a short list; an offender
//! is listed and only goes when renamed; a name that must stay is an exception with its reason.
//! A `CamelCase` name is read as its words. Not seen: a module named inline, a field, a variable.
//! See docs/STYLE.md, rule 3.

use super::functions::is_ident;
use super::functions::spans;
use super::listed::{Found, compare};
use super::{all_production_files, production_view};

/// Words that say nothing; a name made of them is renamed for its subject.
const EMPTY_WORDS: &[&str] = &["helper", "helpers", "util", "utils", "misc", "stuff", "tmp", "foo", "thing", "things"];
/// A leading `do_` says nothing either (`timer_do` ends in it as the dispatcher's own convention).
const EMPTY_PREFIX: &str = "do";
/// A listed figure is exact.
const SLACK: usize = 0;

/// Functions, files, folders and types with an empty word in their name (`path::name` for a
/// function or a type, the path for a file or a folder; 1 each).
const EMPTY_NAMES: &[(&str, usize)] = &[("crates/alpheus-center/src/app/center/input/keys.rs::do_action", 1)];

/// Names that stay, with the reason (key, 1, why). `helper` here is the polkit domain term, the
/// `polkit-agent-helper-1` program the prompt talks to.
const EXCEPTED_NAMES: &[(&str, usize, &str)] = &[
    ("crates/alpheus-common/src/polkit_request/probe.rs::HelperPaths", 1, "where polkit-agent-helper-1 may be found"),
    ("crates/alpheus-polkit-prompt/src/helper/mod.rs::HelperSession", 1, "one run of polkit-agent-helper-1"),
    ("crates/alpheus-polkit-prompt/src/helper_protocol/mod.rs::HelperLine", 1, "one line of polkit-agent-helper-1's output"),
    ("crates/alpheus-common/src/polkit_request/probe.rs::probe_helper", 1, "probes polkit-agent-helper-1, a real program"),
    ("crates/alpheus-polkit-prompt/src/app/mod.rs::on_helper", 1, "the event of polkit-agent-helper-1's output"),
    ("crates/alpheus-polkit-prompt/src/helper", 1, "the client of polkit-agent-helper-1"),
    ("crates/alpheus-polkit-prompt/src/helper_protocol", 1, "the line protocol of polkit-agent-helper-1"),
];

/// The empty word of a name, if it has one; a `CamelCase` name is read as its words.
pub fn empty_word(name: &str) -> Option<&'static str> {
    let name = snake(name);
    let first = name.split('_').next().filter(|w| *w == EMPTY_PREFIX && name.len() > w.len());
    first.map(|_| EMPTY_PREFIX).or_else(|| name.split('_').find_map(|w| EMPTY_WORDS.iter().find(|e| **e == w).copied()))
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The names a file declares: its functions, its structs, enums and traits.
fn declared_names(view: &str) -> Vec<String> {
    let mut names: Vec<String> = spans(view).iter().map(|f| view[f.name_start..f.name_end].to_string()).collect();
    for keyword in ["struct ", "enum ", "trait "] {
        for (at, _) in view.match_indices(keyword) {
            if at == 0 || !is_ident(view.as_bytes()[at - 1]) {
                names.push(view[at + keyword.len()..].chars().take_while(|c| is_ident(*c as u8)).collect());
            }
        }
    }
    names
}

fn measured() -> Found {
    let mut found: Found = Vec::new();
    for (rel, text) in all_production_files() {
        let stem = rel.rsplit('/').next().unwrap_or("").trim_end_matches(".rs");
        if empty_word(stem).is_some() {
            found.push((rel.clone(), 1));
        }
        for dir in rel.match_indices('/').map(|(i, _)| &rel[..i]) {
            let last = dir.rsplit('/').next().unwrap_or("");
            if empty_word(last).is_some() && !found.iter().any(|(k, _)| k == dir) {
                found.push((dir.to_string(), 1));
            }
        }
        for name in declared_names(&production_view(text)) {
            let key = format!("{rel}::{name}");
            if empty_word(&name).is_some() && !found.iter().any(|(k, _)| *k == key) {
                found.push((key, 1));
            }
        }
    }
    found
}

#[test]
fn a_function_or_a_file_gets_no_empty_name() {
    let (over, _) = compare(&measured(), EMPTY_NAMES, EXCEPTED_NAMES, 0, SLACK, "name it for what it does or holds");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_empty_name_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), EMPTY_NAMES, EXCEPTED_NAMES, 0, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn an_empty_word_is_found_between_underscores_only() {
    assert_eq!(empty_word("parse_helper"), Some("helper"));
    assert_eq!(empty_word("do_it"), Some("do"));
    assert_eq!(empty_word("timer_do"), None);
    assert_eq!(empty_word("utils"), Some("utils"));
    assert_eq!(empty_word("redo_temperature"), None);
    assert_eq!(empty_word("doctor"), None);
    assert_eq!(empty_word("PortalHelper"), Some("helper"));
    assert_eq!(empty_word("Helpful"), None);
}
