//! Tests of the restart counts' parser.

use crate::diagnostics::show::*;
use std::fmt::Write as _;

#[test]
fn restarts_from_show_blocks() {
    let loops = parse_restarts(include_bytes!("../../../tests/fixtures/diag-show-restarts.txt"), 3);
    assert_eq!(
        loops,
        [
            Restarts { unit: "example-sync.service".into(), restarts: 7, active: "activating".into(), sub: "auto-restart".into() },
            Restarts { unit: "example-flaky.service".into(), restarts: 3, active: "active".into(), sub: "running".into() },
        ]
    );
    assert_eq!(parse_restarts(include_bytes!("../../../tests/fixtures/diag-show-restarts.txt"), 1).len(), 3);
    assert!(parse_restarts(b"", 3).is_empty());
}

#[test]
fn a_block_without_a_valid_unit_or_count_is_skipped_and_the_list_bounded() {
    let text = "Id=--now\nNRestarts=9\n\nId=a.service\nNRestarts=many\n\nId=b.service\nNRestarts=5\n";
    let loops = parse_restarts(text.as_bytes(), 3);
    assert_eq!(loops.iter().map(|l| l.unit.as_str()).collect::<Vec<_>>(), ["b.service"]);
    let many: String = (0..100).fold(String::new(), |mut out, i| {
        let _ = write!(out, "Id=u{i}.service\nNRestarts={}\n\n", 10 + i);
        out
    });
    let loops = parse_restarts(many.as_bytes(), 3);
    assert_eq!(loops.len(), MAX_LOOPS);
    assert_eq!(loops[0].restarts, 109, "highest first");
}
