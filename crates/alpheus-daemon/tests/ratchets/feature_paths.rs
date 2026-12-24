//! The paths a file names into `crate::features::` and into the features' crates (`leaf_crates.rs`),
//! read from its production code: the `use`
//! trees are expanded, a comment, a string and a `#[cfg(test)]` item are not read. The ratchets on
//! public submodules, deep paths and the graph between features stand on it. See
//! docs/ARCHITECTURE.md, "When code is tidied".

use super::{blanked, production_code_without_comments};

const DAEMON_SRC: &str = "crates/alpheus-daemon/src/";

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn skip_space(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// A path tree's leaf: its segments, and the name `as` gives it.
struct Leaf {
    path: Vec<String>,
    alias: Option<String>,
}

/// One path tree from `i` (`a::b`, `a::{b, c::d}`, `a as e`, `a::*`, `a::{self}`), its leaves
/// pushed to `out` as the segments after `prefix`; the index after the tree. A `self` leaf is its
/// parent.
fn tree(b: &[u8], i: usize, prefix: &[String], out: &mut Vec<Leaf>) -> usize {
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
    let segment = String::from_utf8_lossy(&b[start..i]).into_owned();
    if segment != "self" || path.is_empty() {
        path.push(segment);
    }
    let after = skip_space(b, i);
    if b[after..].starts_with(b"::") {
        return tree(b, after + 2, &path, out);
    }
    // `as name` renames the leaf; it is not a segment.
    if b[after..].starts_with(b"as") && b.get(after + 2).is_some_and(u8::is_ascii_whitespace) {
        let name = skip_space(b, after + 2);
        let end = name + b[name..].iter().take_while(|c| is_ident(**c)).count();
        out.push(Leaf { path, alias: Some(String::from_utf8_lossy(&b[name..end]).into_owned()) });
        return end;
    }
    out.push(Leaf { path, alias: None });
    i
}

/// The offsets of `word` in `code` that start a path: not the end of an identifier or of a longer
/// path (`other_crate::`, `a::super::`). A leading `::` (`::alpheus_notify::notify`) starts one.
fn starts(code: &str, word: &str) -> Vec<usize> {
    let b = code.as_bytes();
    let leading = |at: usize| at >= 2 && b[at - 2] == b':' && (at == 2 || !(is_ident(b[at - 3]) || b[at - 3] == b'>'));
    code.match_indices(word)
        .map(|(at, _)| at)
        .filter(|&at| at == 0 || !(is_ident(b[at - 1]) || b[at - 1] == b':' && !leading(at)))
        .collect()
}

/// The module path of a daemon file (`["features", "osd", "surface"]`), `None` elsewhere.
fn module_of(rel: &str) -> Option<Vec<String>> {
    let rest = rel.strip_prefix(DAEMON_SRC)?.strip_suffix(".rs")?;
    let mut parts: Vec<String> = rest.split('/').map(str::to_string).collect();
    if matches!(parts.last().map(String::as_str), Some("mod" | "lib" | "main")) {
        parts.pop();
    }
    Some(parts)
}

/// Every path into a feature that the production code of `text` (the file `rel`) names, one entry
/// per leaf, as its segments after `features` (`["launcher", "scan", "Catalog"]`). The spellings
/// that count: `crate::features::...`, a `crate::{features::...}` group, `super::` chains resolved
/// against `rel` (`super::super::launcher::x` from `features/<f>/x.rs`), and a name that
/// `use crate::features;`, `use crate::features as f;` or `use crate::features::quick;` brings
/// in, followed by `::` wherever it is written. An inline module's own `super::` is read as the
/// file's.
pub fn feature_paths(rel: &str, text: &str) -> Vec<Vec<String>> {
    let code = blanked(&production_code_without_comments(text));
    let b = code.as_bytes();
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut aliases: Vec<(String, Vec<String>)> = Vec::new();
    for at in starts(&code, "crate::") {
        let mut leaves = Vec::new();
        tree(b, at + "crate::".len(), &[], &mut leaves);
        for leaf in leaves.into_iter().filter(|l| l.path[0] == "features") {
            let rest = leaf.path[1..].to_vec();
            match rest.len() {
                0 => aliases.push((leaf.alias.unwrap_or_else(|| "features".into()), Vec::new())),
                1 => {
                    aliases.push((leaf.alias.unwrap_or_else(|| rest[0].clone()), rest.clone()));
                    out.push(rest);
                }
                _ => out.push(rest),
            }
        }
    }
    if let Some(module) = module_of(rel) {
        for at in starts(&code, "super::") {
            let mut end = at;
            let mut up = 0;
            while code[end..].starts_with("super::") {
                end += "super::".len();
                up += 1;
            }
            if up > module.len() || module[..module.len() - up].first().is_none_or(|m| m != "features") {
                continue;
            }
            let prefix = module[1..module.len() - up].to_vec();
            let mut leaves = Vec::new();
            tree(b, end, &prefix, &mut leaves);
            out.extend(leaves.into_iter().map(|l| l.path));
        }
    }
    aliases.sort();
    aliases.dedup();
    for (name, prefix) in aliases {
        let word = format!("{name}::");
        for at in starts(&code, &word) {
            let mut leaves = Vec::new();
            tree(b, at + word.len(), &prefix, &mut leaves);
            out.extend(leaves.into_iter().map(|l| l.path));
        }
    }
    let roots = super::leaf_crates::roots();
    let below = |path: &[String]| super::leaf_crates::modules_below(roots, path);
    out.extend(crate_paths(&code, &below).iter().filter_map(|p| super::leaf_crates::feature_path(roots, p)));
    out
}

/// Whether the path at `at` is the tree of a `use` item: a name it brings in is followed.
fn in_use(code: &str, at: usize) -> bool {
    let before = code[..at].trim_end();
    before.strip_suffix("::").unwrap_or(before).trim_end().ends_with("use")
}

/// Every path of `code` that starts in an `alpheus_*` crate, one entry per leaf, the crate first
/// (`["alpheus_notify", "notify", "bubbles", "X"]`): written in full, or through a module name
/// that a `use` of the file brought in (`use alpheus_notify::notify as model;` then
/// `model::bubbles::X`), a `use` of such a name included. A name that `as` gives is followed
/// whatever its case (`use alpheus_x::r::m as M;`), and a glob in a `use` brings in every module
/// `below` knows under its path (`use alpheus_notify::notify::*;` then `bubbles::Rows`).
pub fn crate_paths(code: &str, below: &dyn Fn(&[String]) -> Vec<String>) -> Vec<Vec<String>> {
    let b = code.as_bytes();
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut names: Vec<(String, Vec<String>)> = Vec::new();
    let mut read = |start: usize, at: usize, prefix: &[String], names: &mut Vec<(String, Vec<String>)>| {
        let mut leaves = Vec::new();
        tree(b, at, prefix, &mut leaves);
        for leaf in leaves {
            let used = in_use(code, start);
            let parent = &leaf.path[..leaf.path.len() - 1];
            let brought: Vec<(String, Vec<String>)> = match leaf.alias {
                Some(name) => vec![(name, leaf.path.clone())],
                None if leaf.path.ends_with(&["*".to_string()]) && used => {
                    below(parent).into_iter().map(|m| (m.clone(), [parent, &[m]].concat())).collect()
                }
                None => {
                    let name = leaf.path[leaf.path.len() - 1].clone();
                    let module = name.starts_with(|c: char| c.is_ascii_lowercase());
                    if module { vec![(name, leaf.path.clone())] } else { Vec::new() }
                }
            };
            for (name, path) in brought {
                if used && !names.iter().any(|(n, _)| *n == name) {
                    names.push((name, path));
                }
            }
            out.push(leaf.path);
        }
    };
    for at in starts(code, "alpheus_") {
        read(at, at, &[], &mut names);
    }
    let mut next = 0;
    while next < names.len() && next < 64 {
        let (name, prefix) = names[next].clone();
        let word = format!("{name}::");
        for at in starts(code, &word) {
            read(at, at + word.len(), &prefix, &mut names);
        }
        next += 1;
    }
    out
}

/// The `mod` items at the top level of a `mod.rs`, as (public at any reach, name); a `#[cfg(test)]`
/// one is not read. `pub(crate)`, `pub(super)` and `pub(in path)` are all public here.
pub fn top_mods(text: &str) -> Vec<(bool, String)> {
    let code = production_code_without_comments(text);
    code.lines()
        .filter_map(|line| {
            let (public, rest) = match line.strip_prefix("pub") {
                Some(r) if r.starts_with('(') => (true, r.split_once(')').map_or(r, |(_, t)| t)),
                Some(r) if r.starts_with(char::is_whitespace) => (true, r),
                _ => (false, line),
            };
            let name = rest.trim_start().strip_prefix("mod ")?;
            let name: String = name.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            (!name.is_empty()).then_some((public, name))
        })
        .collect()
}

/// The `pub mod` items at the top level of a `mod.rs` (any reach), `testing` and the
/// `#[cfg(test)]` ones left out.
pub fn pub_mods(text: &str) -> usize {
    top_mods(text).into_iter().filter(|(public, name)| *public && name != "testing").count()
}

/// One `use` of a `mod.rs` that reaches another crate of the workspace: the name it gives, the full
/// path it names (`["alpheus_timer", "poweroff", "shutdown"]`, a private `use alpheus_timer::poweroff;`
/// before it resolved), and whether it is a `pub use` (any reach). A glob's name is `*`.
#[derive(Debug, PartialEq)]
pub struct Reexport {
    pub name: String,
    pub path: Vec<String>,
    pub public: bool,
}

/// The `use` items of `text` whose path starts in an `alpheus_*` crate, directly or through a name
/// that an earlier `use` of the file brought in. A module that a feature's `mod.rs` re-exports from
/// its family crate is as reachable as a `pub mod`: the ratchets on submodules count it.
pub fn crate_uses(text: &str) -> Vec<Reexport> {
    let code = blanked(&production_code_without_comments(text));
    let b = code.as_bytes();
    let mut out: Vec<Reexport> = Vec::new();
    for at in starts(&code, "use ") {
        let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
        let public = line.trim_start().starts_with("pub");
        if !(line.trim().is_empty() || public && line.trim_end().ends_with([')', 'b'])) {
            continue;
        }
        let mut leaves = Vec::new();
        tree(b, at + "use ".len(), &[], &mut leaves);
        for leaf in leaves {
            let known = out.iter().find(|u| u.name == leaf.path[0]).map(|u| u.path.clone());
            let path = match known {
                Some(prefix) => [prefix, leaf.path[1..].to_vec()].concat(),
                None => leaf.path,
            };
            if path[0].starts_with("alpheus_") {
                let name = leaf.alias.unwrap_or_else(|| path[path.len() - 1].clone());
                out.push(Reexport { name, path, public });
            }
        }
    }
    out
}

/// The paths of `text` (the file `rel`) into a submodule of another feature than `own`:
/// `<f>::<m>` with `f != own` and `<m>` one of `f`'s submodules, as `(f, m)`. `submodules` answers
/// for a feature and a name.
pub fn deep_paths(rel: &str, text: &str, own: Option<&str>, submodules: &dyn Fn(&str, &str) -> bool) -> Vec<(String, String)> {
    feature_paths(rel, text)
        .into_iter()
        .filter(|p| p.len() >= 2 && Some(p[0].as_str()) != own && submodules(&p[0], &p[1]))
        .map(|p| (p[0].clone(), p[1].clone()))
        .collect()
}

/// The feature a workspace path lies in (`crates/alpheus-daemon/src/features/<f>/...`), or is when the feature
/// is one file (`crates/alpheus-daemon/src/features/<f>.rs`; `features/mod.rs`, the list, is none).
pub fn feature_of(rel: &str) -> Option<&str> {
    let rest = rel.strip_prefix("crates/alpheus-daemon/src/features/")?;
    rest.split_once('/').map(|(f, _)| f).or_else(|| rest.strip_suffix(".rs").filter(|f| *f != "mod"))
}

#[cfg(test)]
const FILE: &str = "crates/alpheus-daemon/src/features/notes/app.rs";

#[cfg(test)]
fn joined(rel: &str, text: &str) -> Vec<String> {
    feature_paths(rel, text).iter().map(|p| p.join("::")).collect()
}

#[test]
fn a_brace_group_is_expanded_into_one_path_per_member() {
    let text = "use crate::features::launcher::{host::x, scan::Catalog};\nuse crate::features::{\n    portal::PortalAsk,\n    wifi::Wifi as W,\n    quick::*,\n};\nuse crate::features::a::{self, b};\n";
    let paths = joined(FILE, text);
    assert!(paths.starts_with(
        &["launcher::host::x", "launcher::scan::Catalog", "portal::PortalAsk", "wifi::Wifi", "quick::*", "a", "a::b"].map(String::from)
    ));
}

#[test]
fn a_path_in_a_comment_a_string_or_a_test_item_is_not_read() {
    let text = "// use crate::features::a::b;\n/// see crate::features::c::d\nconst S: &str = \"crate::features::e::f\";\n#[cfg(test)]\nmod tests {\n    use crate::features::g::h;\n}\nfn f() {\n    let _ = crate::features::i::j::k();\n}\n";
    assert_eq!(joined(FILE, text), ["i::j::k"]);
}

#[test]
fn a_prefix_that_continues_an_identifier_or_a_path_is_not_one() {
    assert!(joined(FILE, "use other_crate::features::a::b;\nuse x::crate::features::c::d;\n").is_empty());
}

#[test]
fn a_group_at_the_crate_root_is_read() {
    let text = "use crate::{features::launcher::history::X, config::C, features::{quick::Q}};\n";
    assert_eq!(joined(FILE, text), ["launcher::history::X", "quick::Q"]);
}

#[test]
fn super_chains_are_resolved_against_the_file() {
    let deep = "crates/alpheus-daemon/src/features/notes/x.rs";
    assert_eq!(joined(deep, "use super::super::launcher::history::X;\n"), ["launcher::history::X"]);
    assert_eq!(joined(deep, "use super::super::super::config::C;\n"), Vec::<String>::new());
    let root = "crates/alpheus-daemon/src/features/notes/mod.rs";
    assert_eq!(joined(root, "use super::launcher::history::X;\n"), ["launcher::history::X"]);
    assert_eq!(joined(root, "use super::{launcher::history::X, wifi::W};\n"), ["launcher::history::X", "wifi::W"]);
    // From a sibling file `super::` is the feature itself.
    assert_eq!(joined(FILE, "use super::history::X;\n"), ["notes::history::X"]);
    assert!(joined("crates/alpheus-lock/src/x.rs", "use super::a::B;\n").is_empty());
}

#[test]
fn a_feature_imported_alone_or_renamed_is_followed_where_it_is_used() {
    let text = "use crate::features::launcher;\nuse crate::features::quick as q;\nfn f() {\n    let _ = launcher::history::X;\n    q::bt::Y::new();\n}\n";
    assert_eq!(joined(FILE, text), ["launcher", "quick", "launcher::history::X", "quick::bt::Y::new"]);
}

#[test]
fn the_features_module_imported_is_followed_too() {
    let text = "use crate::features;\nuse crate::features as f;\nfn g() {\n    let _ = features::launcher::history::X;\n    let _ = f::wifi::W;\n}\n";
    assert_eq!(joined(FILE, text), ["wifi::W", "launcher::history::X"]);
}

#[test]
fn a_deep_path_enters_a_submodule_of_another_feature() {
    let known = |f: &str, m: &str| f == "launcher" && matches!(m, "history" | "scan");
    let text = "use crate::features::launcher::history::X;\nuse crate::features::launcher::{scan::C, Item};\nuse crate::features::launcher::Row;\nuse crate::features::notes::NotesApp;\n";
    let deep = deep_paths(FILE, text, Some("notes"), &known);
    assert_eq!(deep, [("launcher".to_string(), "history".to_string()), ("launcher".to_string(), "scan".to_string())]);
}

#[test]
fn a_path_into_the_callers_own_feature_is_not_deep() {
    let known = |_: &str, m: &str| m == "history";
    let text = "use crate::features::launcher::history::X;\n";
    assert!(deep_paths(FILE, text, Some("launcher"), &known).is_empty());
    assert_eq!(deep_paths(FILE, text, None, &known).len(), 1);
}

#[test]
fn only_the_top_level_public_submodules_of_a_mod_rs_count() {
    let text = "pub mod a;\npub(crate) mod b;\npub(crate) mod testing;\nmod c;\n#[cfg(test)]\npub mod fake;\npub mod inline {\n    pub mod nested;\n}\n// pub mod d;\n";
    assert_eq!(pub_mods(text), 3);
}

#[test]
fn a_public_submodule_counts_whatever_its_reach() {
    assert_eq!(pub_mods("pub(super) mod x;\npub(in crate::features) mod y;\npub(self) mod z;\npub use a::b;\npubmod w;\n"), 3);
    let all: Vec<(bool, String)> = top_mods("mod c;\npub(super) mod x;\n");
    assert_eq!(all, [(false, "c".to_string()), (true, "x".to_string())]);
}

#[test]
fn a_feature_is_named_by_its_folder() {
    assert_eq!(feature_of("crates/alpheus-daemon/src/features/osd/surface.rs"), Some("osd"));
    assert_eq!(feature_of("crates/alpheus-daemon/src/features/mod.rs"), None);
    assert_eq!(feature_of("crates/alpheus-daemon/src/wayland/app/mod.rs"), None);
}

#[test]
fn a_use_into_a_workspace_crate_is_read_with_its_reach_and_through_a_private_name() {
    let text = "use alpheus_timer::model;\npub use model::{Timer, lockscreen, shutdown as off};\npub(crate) use alpheus_shield::shield::usb;\nuse std::fmt;\npub use app::Out;\n// pub use alpheus_x::y;\n";
    let found: Vec<(String, String, bool)> = crate_uses(text).into_iter().map(|u| (u.name, u.path.join("::"), u.public)).collect();
    let row = |name: &str, path: &str, public| (name.to_string(), path.to_string(), public);
    assert_eq!(
        found,
        [
            row("model", "alpheus_timer::model", false),
            row("Timer", "alpheus_timer::model::Timer", true),
            row("lockscreen", "alpheus_timer::model::lockscreen", true),
            row("off", "alpheus_timer::model::shutdown", true),
            row("usb", "alpheus_shield::shield::usb", true),
        ]
    );
}

#[test]
fn a_path_into_a_workspace_crate_is_read_in_full_and_through_a_name_a_use_brought_in() {
    let text = "use alpheus_notify::notify as model;\nuse alpheus_status::media::{popup, Players};\nuse model::bubbles;\n// alpheus_x::y\nfn f() {\n    let _ = model::rules::R;\n    popup::rows();\n    bubbles::Row::new();\n    alpheus_timer::model::steps::step();\n    step::x();\n}\n";
    let found = crate_joined(text);
    assert_eq!(
        found,
        [
            "alpheus_notify::notify",
            "alpheus_status::media::popup",
            "alpheus_status::media::Players",
            "alpheus_timer::model::steps::step",
            "alpheus_notify::notify::bubbles",
            "alpheus_notify::notify::rules::R",
            "alpheus_status::media::popup::rows",
            "alpheus_notify::notify::bubbles::Row::new",
        ]
    );
}

#[cfg(test)]
fn crate_joined(text: &str) -> Vec<String> {
    // The tree the canaries read: one crate, its root `notify` over `bubbles` and `rules`.
    let below = |path: &[String]| -> Vec<String> {
        let names: &[&str] = match path.join("::").as_str() {
            "alpheus_notify" => &["notify"],
            "alpheus_notify::notify" => &["bubbles", "rules"],
            _ => &[],
        };
        names.iter().map(|s| s.to_string()).collect()
    };
    crate_paths(&blanked(&production_code_without_comments(text)), &below).iter().map(|p| p.join("::")).collect()
}

#[test]
fn a_path_with_a_leading_double_colon_is_read() {
    let text = "use ::alpheus_notify::notify as model;\nfn f() {\n    ::alpheus_notify::notify::bubbles::rows();\n    model::rules::R;\n    x::alpheus_notify::notify::bubbles::no();\n}\n";
    assert_eq!(crate_joined(text), ["alpheus_notify::notify", "alpheus_notify::notify::bubbles::rows", "alpheus_notify::notify::rules::R"]);
}

#[test]
fn a_glob_brings_in_every_module_below_its_path() {
    let root = "use alpheus_notify::notify::*;\nfn f() {\n    bubbles::Rows::new();\n    other::x();\n}\n";
    assert_eq!(crate_joined(root), ["alpheus_notify::notify::*", "alpheus_notify::notify::bubbles::Rows::new"]);
    let krate = "use alpheus_notify::*;\nuse notify::rules;\nfn f() { rules::R; }\n";
    assert_eq!(crate_joined(krate), ["alpheus_notify::*", "alpheus_notify::notify::rules", "alpheus_notify::notify::rules::R"]);
}

#[test]
fn a_module_renamed_with_a_capital_is_followed() {
    let text =
        "use alpheus_notify::notify::bubbles as B;\nuse alpheus_notify::notify as N;\nfn f() {\n    B::rows();\n    N::rules::R;\n}\n";
    assert_eq!(
        crate_joined(text),
        [
            "alpheus_notify::notify::bubbles",
            "alpheus_notify::notify",
            "alpheus_notify::notify::bubbles::rows",
            "alpheus_notify::notify::rules::R"
        ]
    );
}
