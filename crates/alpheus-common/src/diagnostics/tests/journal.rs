//! Tests of the journal entries' parser.

use crate::diagnostics::journal::*;
use std::fmt::Write as _;

const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/diag-journal.jsonl");

#[test]
fn journal_entries_keep_only_named_fields() {
    let (entries, more) = parse_entries(FIXTURE, 100);
    assert!(!more);
    assert_eq!(entries.len(), 3, "the invalid cursor is dropped");
    assert_eq!(
        entries[0],
        Entry {
            cursor: "s=0000000000000000;i=1;b=0000000000000000;m=1;t=1;x=1".into(),
            time_us: 1_763_700_000_000_000,
            priority: 3,
            ident: "example-app".into(),
            unit: "example-app.service".into(),
            pid: Some(4242),
            message: "it broke".into(),
        }
    );
    let shown = format!("{entries:?}");
    for secret in ["host-01", "not-for-us", "00000000000000000000000000000000", "_CMDLINE"] {
        assert!(!shown.contains(secret), "{secret} reached an entry");
    }
}

#[test]
fn journal_message_forms() {
    let (entries, _) = parse_entries(FIXTURE, 100);
    assert_eq!(entries[1].message, "hi\u{fffd}", "a byte array is read lossily");
    assert_eq!(
        (entries[1].ident.as_str(), entries[1].unit.as_str(), entries[1].pid),
        ("example-sync", "example-sync.service", None),
        "_COMM and the user unit"
    );
    assert_eq!(entries[2].message, TOO_LONG, "null");
    let long = format!(r#"{{"__CURSOR":"c1","MESSAGE":"{}\u001b[2J"}}"#, "m".repeat(2000));
    let (e, _) = parse_entries(long.as_bytes(), 10);
    assert_eq!(e[0].message.chars().count(), MAX_MESSAGE);
    assert_eq!(e[0].priority, 6, "no priority reads as info");
}

#[test]
fn a_partial_last_line_is_ignored() {
    let cut = &FIXTURE[..FIXTURE.len() - 200];
    let (entries, more) = parse_entries(cut, 100);
    assert!(!more);
    assert!(entries.len() < 3 && !entries.is_empty());
    assert_eq!(parse_entries(b"{\"__CURSOR\":\"c1\",\"MESS", 10).0, vec![]);
    assert_eq!(parse_entries(b"", 10), (vec![], false));
}

#[test]
fn more_than_max_keeps_the_first_and_says_so() {
    let lines: String = (0..5).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{{\"__CURSOR\":\"c{i}\",\"MESSAGE\":\"m{i}\"}}");
        out
    });
    let (entries, more) = parse_entries(lines.as_bytes(), 3);
    assert!(more);
    assert_eq!(entries.iter().map(|e| e.cursor.as_str()).collect::<Vec<_>>(), ["c0", "c1", "c2"]);
    assert!(!parse_entries(lines.as_bytes(), 5).1);
}
