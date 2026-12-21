//! A function or a file named for what it is not: `helper`, `utils`, `misc`, `stuff`, `tmp`, a
//! leading `do_`. A name is split at `_` and each word is looked up in a short list; an offender
//! is listed and only goes when renamed. See docs/STYLE.md, rule 3.

use super::functions::spans;
use super::listed::{Found, compare};
use super::{all_production_files, blanked, production_code};

/// Words that say nothing; a name made of them is renamed for its subject.
const EMPTY_WORDS: &[&str] = &["helper", "helpers", "util", "utils", "misc", "stuff", "tmp", "foo", "thing", "things"];
/// A leading `do_` says nothing either (`timer_do` ends in it as the dispatcher's own convention).
const EMPTY_PREFIX: &str = "do";
/// A listed figure is exact.
const SLACK: usize = 0;

/// Functions and files with an empty word in their name (`path::name` for a function, the path
/// for a file; 1 each).
const EMPTY_NAMES: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/input.rs::do_action", 1),
    ("crates/alpheus-common/src/polkit_request.rs::probe_helper", 1),
    ("crates/alpheus-polkit-prompt/src/app.rs::on_helper", 1),
    ("crates/alpheus-polkit-prompt/src/helper.rs", 1),
    ("crates/alpheus-polkit-prompt/src/helper_protocol.rs", 1),
];

/// The empty word of a name, if it has one.
pub fn empty_word(name: &str) -> Option<&'static str> {
    let first = name.split('_').next().filter(|w| *w == EMPTY_PREFIX && name.len() > w.len());
    first.map(|_| EMPTY_PREFIX).or_else(|| name.split('_').find_map(|w| EMPTY_WORDS.iter().find(|e| **e == w).copied()))
}

fn measured() -> Found {
    let mut found: Found = Vec::new();
    for (rel, text) in all_production_files() {
        let stem = rel.rsplit('/').next().unwrap_or("").trim_end_matches(".rs");
        if empty_word(stem).is_some() {
            found.push((rel.clone(), 1));
        }
        let view = blanked(&production_code(&text));
        for f in spans(&view) {
            let name = &view[f.name_start..f.name_end];
            let key = format!("{rel}::{name}");
            if empty_word(name).is_some() && !found.iter().any(|(k, _)| *k == key) {
                found.push((key, 1));
            }
        }
    }
    found
}

#[test]
fn a_function_or_a_file_gets_no_empty_name() {
    let (over, _) = compare(&measured(), EMPTY_NAMES, 0, SLACK, "name it for what it does or holds");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_empty_name_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), EMPTY_NAMES, 0, SLACK, "");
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
}
