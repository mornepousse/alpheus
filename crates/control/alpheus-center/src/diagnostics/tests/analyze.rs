//! Tests of `systemd-analyze`'s parsers.

use crate::diagnostics::analyze::*;

#[test]
fn blame_and_timespans() {
    assert_eq!(parse_timespan("1min 2.345s"), Some(62_345));
    assert_eq!(parse_timespan("812ms"), Some(812));
    assert_eq!(parse_timespan("44.764s"), Some(44_764));
    assert_eq!(parse_timespan("1h 2min 3s"), Some(3_723_000));
    assert_eq!(parse_timespan("2d 1h"), Some(176_400_000));
    assert_eq!(parse_timespan("15us"), Some(0));
    assert_eq!(parse_timespan("1500us"), Some(2), "rounded to the nearest millisecond");
    assert_eq!(parse_timespan(""), None);
    assert_eq!(parse_timespan("garbage"), None);
    assert_eq!(parse_timespan("12"), None, "no unit");
    assert_eq!(parse_timespan("1s example.service"), None, "a name is not a time");

    let blame = parse_blame(include_str!("../../../tests/fixtures/diag-blame.txt"), 10);
    assert_eq!(
        blame,
        [
            Blame { duration_ms: 62_345, unit: "example-sync.service".into() },
            Blame { duration_ms: 44_764, unit: "example-app.service".into() },
            Blame { duration_ms: 812, unit: "mnt-data.mount".into() },
            Blame { duration_ms: 0, unit: "example-fast.service".into() },
            Blame { duration_ms: 3_723_000, unit: "example-long.service".into() },
        ],
        "the garbage line is skipped"
    );
    assert_eq!(parse_blame(include_str!("../../../tests/fixtures/diag-blame.txt"), 2).len(), 2);
}

#[test]
fn hostile_spans_saturate_instead_of_overflowing() {
    let huge = "9999999999999999y ".repeat(40);
    assert_eq!(parse_timespan(&huge), Some(u64::MAX));
    let blame = parse_blame(&format!("{huge}example.service\n"), 10);
    assert_eq!(blame[0].duration_ms, u64::MAX);
}

#[test]
fn a_hostile_unit_name_is_dropped() {
    assert!(parse_blame("1s --now\n2s a b.service\n", 10).is_empty(), "never a name that fails the unit check");
}
