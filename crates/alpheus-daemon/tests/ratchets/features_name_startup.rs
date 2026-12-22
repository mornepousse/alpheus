//! A feature never names `crate::startup`: the dependency runs down, from the root to the feature,
//! never up. What a feature needs of the root (`Mail`, a source's entry point) moves to a layer
//! below (`sources`, `session_bus`) or comes in as an argument. Every `crate::startup` in a
//! feature's production code is counted, file by file, and only goes down, target 0. See
//! docs/ARCHITECTURE.md, "Invariants" (I1a).

use super::{feature_of, production_code_without_comments, production_files};

const DAEMON: &str = "crates/alpheus-daemon/";

/// Files under `features/` that name `crate::startup`, and how many times (daemon-relative path,
/// count), sorted by path.
const NAMED_BY_FILE: &[(&str, usize)] = &[
    ("src/features/captures/app.rs", 1),
    ("src/features/launcher/host/scan_mail.rs", 1),
    ("src/features/resources/app.rs", 1),
    ("src/features/settings/apply/bar/mod.rs", 1),
    ("src/features/shield/app/mod.rs", 1),
    ("src/features/tools/app/mod.rs", 1),
    ("src/features/wallpaper/app/mod.rs", 1),
];

/// The features' files with their count of `crate::startup`, sorted by path.
fn found(files: &[(String, String)]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (rel, text) in files {
        if feature_of(rel).is_none() {
            continue;
        }
        let n = production_code_without_comments(text).matches("crate::startup").count();
        if n > 0 {
            out.push((rel.strip_prefix(DAEMON).unwrap_or(rel).to_string(), n));
        }
    }
    out.sort();
    out
}

/// What differs between the rows and the code; empty when they agree.
fn differences(found: &[(String, usize)], rows: &[(&str, usize)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, n) in found {
        match rows.iter().find(|(p, _)| p == path) {
            None => out.push(format!("{path}: names crate::startup {n} times, not listed: a feature never depends on the root")),
            Some((_, row)) if n > row => out.push(format!("{path}: {n} names of crate::startup, over {row}")),
            Some((_, row)) if n < row => out.push(format!("{path}: {n} names of crate::startup, under {row}: lower the row")),
            _ => {}
        }
    }
    for (path, row) in rows {
        if !found.iter().any(|(p, _)| p == path) {
            out.push(format!("{path}: listed at {row} but names crate::startup no more: remove the row"));
        }
    }
    out
}

#[test]
fn features_name_startup_only_down() {
    let files = production_files(Some("alpheus-daemon"));
    let said = differences(&found(&files), NAMED_BY_FILE);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(NAMED_BY_FILE.windows(2).all(|w| w[0].0 < w[1].0), "NAMED_BY_FILE is sorted by path");
}

#[test]
fn a_new_offender_and_a_stale_row_fail() {
    let f = |p: &str, n| (p.to_string(), n);
    let said = differences(&[f("a", 2), f("b", 1)], &[("a", 1), ("c", 1)]);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("a: 2") && said[0].contains("over 1"));
    assert!(said[1].contains("b:") && said[1].contains("not listed"));
    assert!(said[2].contains("c:") && said[2].contains("remove the row"));
    assert!(differences(&[f("a", 1)], &[("a", 1)]).is_empty());
}
