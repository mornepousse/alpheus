//! The graph between features: two features that use each other are listed, and a new pair fails.
//! An edge is any `crate::features::<g>` named in the production code of `features/<f>/`, with
//! `f != g`. See docs/ARCHITECTURE.md, "Who may call whom".

use super::feature_paths::{feature_of, feature_paths};

/// The pairs that use each other today, each sorted, the list sorted. A pair only leaves.
pub const PAIRS: &[(&str, &str)] = &[
    ("auto", "quick"),
    ("battery", "quick"),
    ("captures", "launcher"),
    ("captures", "voice"),
    ("clipboard", "launcher"),
    ("clipboard", "voice"),
    ("failed", "notify"),
    ("launcher", "power"),
    ("launcher", "quick"),
    ("launcher", "settings"),
    ("launcher", "shield"),
    ("launcher", "timer"),
    ("launcher", "voice"),
    ("launcher", "wallpaper"),
    ("notify", "shield"),
    ("osd", "quick"),
    ("power", "quick"),
    ("quick", "shield"),
    ("quick", "wifi"),
];

/// The directed edges of the files (workspace path, text): `(from, to)` as feature names, each
/// once, sorted. `is_feature` tells a feature's name from another item of `crate::features`.
pub fn edges(files: &[(String, String)], is_feature: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (rel, text) in files {
        let Some(from) = feature_of(rel) else { continue };
        for path in feature_paths(rel, text) {
            if path[0] != from && is_feature(&path[0]) {
                out.push((from.to_string(), path[0].clone()));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The pairs of features with an edge each way, each sorted, the list sorted.
pub fn pairs(edges: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> =
        edges.iter().filter(|(a, b)| a < b && edges.iter().any(|(c, d)| c == b && d == a)).cloned().collect();
    out.sort();
    out
}

/// What differs between the listed pairs and the ones found; empty when they agree.
pub fn differences(found: &[(String, String)], listed: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for (a, b) in found {
        if !listed.contains(&(a.as_str(), b.as_str())) {
            out.push(format!(
                "{a}-{b}: each uses the other: a feature that uses another must not be used by it; move the shared part to `shell/` or `alpheus-common`"
            ));
        }
    }
    for (a, b) in listed {
        if !found.iter().any(|(x, y)| x == a && y == b) {
            out.push(format!("{a}-{b}: listed but no longer two-way: remove it from PAIRS"));
        }
    }
    out
}

#[cfg(test)]
fn file(rel: &str, text: &str) -> (String, String) {
    (format!("crates/alpheus-daemon/src/features/{rel}"), text.to_string())
}

#[cfg(test)]
fn known(name: &str) -> bool {
    ["a", "b", "c"].contains(&name)
}

#[test]
fn an_edge_is_any_path_into_another_feature_in_production_code() {
    let files = [
        file("a/app.rs", "use crate::features::{b::B, c::C};\nuse crate::features::a::Own;\nfn f() { let _ = crate::features::b::g(); }\n"),
        file(
            "b/mod.rs",
            "// use crate::features::c::C;\n#[cfg(test)]\nmod tests {\n    use crate::features::c::C;\n}\nuse crate::features::NOT_A_FEATURE;\n",
        ),
    ];
    assert_eq!(edges(&files, &known), [("a".to_string(), "b".to_string()), ("a".to_string(), "c".to_string())]);
}

#[test]
fn a_pair_needs_an_edge_each_way_and_is_sorted() {
    let e = |a: &str, b: &str| (a.to_string(), b.to_string());
    let edges = [e("a", "b"), e("b", "a"), e("c", "a"), e("a", "d"), e("d", "a")];
    assert_eq!(pairs(&edges), [e("a", "b"), e("a", "d")]);
}

#[test]
fn a_new_pair_and_a_stale_pair_both_fail() {
    let e = |a: &str, b: &str| (a.to_string(), b.to_string());
    let said = differences(&[e("a", "b"), e("c", "d")], &[("a", "b"), ("e", "f")]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("c-d") && said[0].contains("`shell/`"));
    assert!(said[1].contains("e-f") && said[1].contains("remove it"));
    assert!(differences(&[e("a", "b")], &[("a", "b")]).is_empty());
}

#[test]
fn an_alias_a_group_and_a_super_chain_are_edges_too() {
    let files = [
        file("a/app.rs", "use crate::{features::b::B, config::C};\nuse crate::features;\nfn f() { let _ = features::c::X; }\n"),
        file("b/x.rs", "use super::super::a::A;\n"),
    ];
    assert_eq!(
        edges(&files, &known),
        [("a".to_string(), "b".to_string()), ("a".to_string(), "c".to_string()), ("b".to_string(), "a".to_string())]
    );
}
