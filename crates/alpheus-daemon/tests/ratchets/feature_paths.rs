//! The paths a file names into `crate::features::`, read from its production code: the `use`
//! trees are expanded, a comment, a string and a `#[cfg(test)]` item are not read. The ratchets on
//! public submodules, deep paths and the graph between features stand on it. See
//! docs/ARCHITECTURE.md, "When code is tidied".

use super::{blanked, production_code_without_comments};

const PREFIX: &str = "crate::features::";

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn skip_space(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// One path tree from `i` (`a::b`, `a::{b, c::d}`, `a as e`, `a::*`), its leaves pushed to `out`
/// as the segments after `prefix`; the index after the tree.
fn tree(b: &[u8], i: usize, prefix: &[String], out: &mut Vec<Vec<String>>) -> usize {
    let mut i = skip_space(b, i);
    if b.get(i) == Some(&b'{') {
        i += 1;
        loop {
            i = skip_space(b, i);
            match b.get(i) {
                None => return i,
                Some(b'}') => return i + 1,
                Some(b',') => i += 1,
                Some(_) => {
                    let next = tree(b, i, prefix, out);
                    if next == i {
                        return i;
                    }
                    i = next;
                }
            }
        }
    }
    let start = i;
    if b.get(i) == Some(&b'*') {
        i += 1;
    } else {
        while i < b.len() && is_ident(b[i]) {
            i += 1;
        }
    }
    if i == start {
        return i;
    }
    let mut path = prefix.to_vec();
    path.push(String::from_utf8_lossy(&b[start..i]).into_owned());
    let after = skip_space(b, i);
    if b[after..].starts_with(b"::") {
        return tree(b, after + 2, &path, out);
    }
    out.push(path);
    // `as name` renames the leaf; it is not a segment.
    if b[after..].starts_with(b"as") && b.get(after + 2).is_some_and(u8::is_ascii_whitespace) {
        let name = skip_space(b, after + 2);
        return name + b[name..].iter().take_while(|c| is_ident(**c)).count();
    }
    i
}

/// Every path written after `crate::features::` in the production code of `text`, one entry per
/// leaf, as its segments (`["launcher", "scan", "Catalog"]`); a brace group yields one entry per
/// member. A `crate::features::` that continues an identifier (`my_crate::features::`) is not one.
pub fn feature_paths(text: &str) -> Vec<Vec<String>> {
    let code = blanked(&production_code_without_comments(text));
    let b = code.as_bytes();
    let mut out = Vec::new();
    for (at, _) in code.match_indices(PREFIX) {
        if at > 0 && (is_ident(b[at - 1]) || b[at - 1] == b':') {
            continue;
        }
        tree(b, at + PREFIX.len(), &[], &mut out);
    }
    out
}

/// The `pub mod` and `pub(crate) mod` items at the top level of a `mod.rs`, `testing` and the
/// `#[cfg(test)]` ones left out.
pub fn pub_mods(text: &str) -> usize {
    let code = super::production_code(&production_code_without_comments(text));
    code.lines()
        .filter_map(|l| l.strip_prefix("pub(crate) mod ").or_else(|| l.strip_prefix("pub mod ")))
        .filter(|rest| rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().is_some_and(|name| name != "testing"))
        .count()
}

/// The paths of `text` into a submodule of another feature than `own`: `crate::features::<f>::<m>`
/// with `f != own` and `<m>` one of `f`'s submodules, as `(f, m)`. `submodules` answers for a
/// feature and a name.
pub fn deep_paths(text: &str, own: Option<&str>, submodules: &dyn Fn(&str, &str) -> bool) -> Vec<(String, String)> {
    feature_paths(text)
        .into_iter()
        .filter(|p| p.len() >= 2 && Some(p[0].as_str()) != own && submodules(&p[0], &p[1]))
        .map(|p| (p[0].clone(), p[1].clone()))
        .collect()
}

/// The feature a workspace path lies in (`crates/alpheus-daemon/src/features/<f>/...`).
pub fn feature_of(rel: &str) -> Option<&str> {
    let rest = rel.strip_prefix("crates/alpheus-daemon/src/features/")?;
    rest.split_once('/').map(|(f, _)| f)
}

#[test]
fn a_brace_group_is_expanded_into_one_path_per_member() {
    let text = "use crate::features::launcher::{host::x, scan::Catalog};\nuse crate::features::{\n    portal::PortalAsk,\n    wifi::Wifi as W,\n    quick::*,\n};\nuse crate::features::a::{self, b};\n";
    let paths: Vec<String> = feature_paths(text).iter().map(|p| p.join("::")).collect();
    assert_eq!(paths, ["launcher::host::x", "launcher::scan::Catalog", "portal::PortalAsk", "wifi::Wifi", "quick::*", "a::self", "a::b"]);
}

#[test]
fn a_path_in_a_comment_a_string_or_a_test_item_is_not_read() {
    let text = "// use crate::features::a::b;\n/// see crate::features::c::d\nconst S: &str = \"crate::features::e::f\";\n#[cfg(test)]\nmod tests {\n    use crate::features::g::h;\n}\nfn f() {\n    let _ = crate::features::i::j::k();\n}\n";
    let paths: Vec<String> = feature_paths(text).iter().map(|p| p.join("::")).collect();
    assert_eq!(paths, ["i::j::k"]);
}

#[test]
fn a_prefix_that_continues_an_identifier_or_a_path_is_not_one() {
    assert!(feature_paths("use other_crate::features::a::b;\nuse x::crate::features::c::d;\n").is_empty());
}

#[test]
fn a_deep_path_enters_a_submodule_of_another_feature() {
    let known = |f: &str, m: &str| f == "launcher" && matches!(m, "history" | "scan");
    let text = "use crate::features::launcher::history::X;\nuse crate::features::launcher::{scan::C, Item};\nuse crate::features::launcher::Row;\nuse crate::features::notes::NotesApp;\n";
    let deep = deep_paths(text, Some("notes"), &known);
    assert_eq!(deep, [("launcher".to_string(), "history".to_string()), ("launcher".to_string(), "scan".to_string())]);
}

#[test]
fn a_path_into_the_callers_own_feature_is_not_deep() {
    let known = |_: &str, m: &str| m == "history";
    let text = "use crate::features::launcher::history::X;\n";
    assert!(deep_paths(text, Some("launcher"), &known).is_empty());
    assert_eq!(deep_paths(text, None, &known).len(), 1);
}

#[test]
fn only_the_top_level_public_submodules_of_a_mod_rs_count() {
    let text = "pub mod a;\npub(crate) mod b;\npub(crate) mod testing;\nmod c;\n#[cfg(test)]\npub mod fake;\npub mod inline {\n    pub mod nested;\n}\n// pub mod d;\n";
    assert_eq!(pub_mods(text), 3);
}

#[test]
fn a_feature_is_named_by_its_folder() {
    assert_eq!(feature_of("crates/alpheus-daemon/src/features/osd/surface.rs"), Some("osd"));
    assert_eq!(feature_of("crates/alpheus-daemon/src/features/mod.rs"), None);
    assert_eq!(feature_of("crates/alpheus-daemon/src/wayland.rs"), None);
}
