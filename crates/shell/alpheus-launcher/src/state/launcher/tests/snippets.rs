//! Tests for the `;` snippets prefix: ranking, activation (copy/type), placeholder expansion and
//! query-history privacy.

use super::launcher::{NOW, launcher, sources, typed};
use crate::state::launcher::*;
use alpheus_common::exec::argv::Argv;
use alpheus_config::launcher::snippets::Snippet;
use std::path::PathBuf;

fn sample_snippets() -> Vec<Snippet> {
    vec![
        Snippet { name: "Signature".into(), key: "sig".into(), text: "Best regards,\nAlice".into() },
        Snippet { name: "ISO date".into(), key: "iso".into(), text: "date={date}".into() },
        Snippet { name: "Fresh ID".into(), key: "id".into(), text: "{uuid}".into() },
    ]
}

#[test]
fn semicolon_prefix_is_claimed_only_when_snippets_are_loaded() {
    let mut l = launcher();
    typed(&mut l, ";iso");
    assert_eq!(l.prefixed(), None, "without snippets, `;` is plain text");

    l.set_snippets(sample_snippets());
    assert_eq!(l.prefixed(), Some((Prefix::Snippet, "iso")));
    assert_eq!(sources(&l), [Source::Snippet(1)]);
}

#[test]
fn bare_semicolon_lists_snippets_in_file_order_and_exact_key_wins() {
    let mut l = launcher();
    l.set_snippets(sample_snippets());
    typed(&mut l, ";");
    assert_eq!(sources(&l), [Source::Snippet(0), Source::Snippet(1), Source::Snippet(2)]);

    l.key(Key::CtrlU);
    typed(&mut l, ";sig");
    assert_eq!(sources(&l).first().copied(), Some(Source::Snippet(0)));

    l.key(Key::CtrlU);
    typed(&mut l, ";regards");
    assert_eq!(sources(&l), [Source::Snippet(0)], "body text matches too");
}

#[test]
fn enter_and_ctrl_c_copy_expanded_snippet_without_history_record() {
    let mut l = launcher();
    l.set_snippets(sample_snippets());
    typed(&mut l, ";id");
    // "ISO date" matches `id` fuzzily too; the exact key ranks first, so Enter takes it.
    assert_eq!(sources(&l).first().copied(), Some(Source::Snippet(2)));

    let Outcome::Activate(Activation::Copy { text: first, record: r1 }) = l.key(Key::Enter) else {
        panic!("Enter on a snippet row must copy");
    };
    assert_eq!(r1, None, "snippets are never recorded in launcher-history");
    assert_eq!(first.len(), 36);
    assert_eq!(first.as_bytes()[14], b'4');

    let Outcome::Activate(Activation::Copy { text: second, record: r2 }) = l.key(Key::CtrlC) else {
        panic!("Ctrl+C on a snippet row must copy");
    };
    assert_eq!(r2, None);
    assert_ne!(first, second, "each activation generates a fresh UUID");
}

#[test]
fn shift_enter_types_when_configured_else_copies_without_history() {
    let mut l = launcher();
    l.set_snippets(sample_snippets());
    typed(&mut l, ";sig");
    // No `type_argv`: Shift+Enter falls back to Copy.
    assert_eq!(l.key(Key::ShiftEnter), Outcome::Activate(Activation::Copy { text: "Best regards,\nAlice".into(), record: None }));

    let config = LauncherConfig { copy: None, type_argv: Some(Argv::fixed(&["wtype", "-"])), ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, Vec::new(), History::empty(200), NOW);
    l.set_snippets(sample_snippets());
    typed(&mut l, ";sig");
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "no copy command");
    assert_eq!(l.key(Key::ShiftEnter), Outcome::Activate(Activation::Type { text: "Best regards,\nAlice".into(), record: String::new() }));
}

#[test]
fn semicolon_queries_are_never_kept_in_query_history() {
    let mut l = launcher();
    l.queries_path = Some(PathBuf::from("/tmp/unused-queries"));
    typed(&mut l, ";secret");
    let copy = Activation::Copy { text: "x".into(), record: None };
    assert!(!l.keeps_query(&copy), "never kept even without snippets loaded");

    l.set_snippets(sample_snippets());
    assert!(!l.keeps_query(&copy), "never kept with snippets loaded");
}
