//! Leaves that share a crate stay leaves. The pure halves of wave C's small leaves are one to four
//! files each, too few for a crate each (the daemon's guards ask five files of a moved crate), so
//! they move by family: `alpheus-popups` and `alpheus-status`, one top-level module per leaf. The
//! edge test sees one crate there; this one keeps a leaf from naming the leaf beside it: by its
//! path, through a re-export at the crate's root, or through a glob of the root or of the parent.

use crate::source::{closing_brace, find_word, is_test_file, mask, read, root, rust_files};

/// The crates that hold several leaves, one per top-level module.
const FAMILIES: &[&str] = &["alpheus-popups", "alpheus-status", "alpheus-notify", "alpheus-shield", "alpheus-settings"];

/// The top-level modules of a crate: the `pub mod <name>;` lines of its `lib.rs`.
fn modules(lib: &str) -> Vec<String> {
    lib.lines().filter_map(|l| Some(l.strip_prefix("pub mod ")?.strip_suffix(';')?.to_string())).collect()
}

/// A source's code without its comments, its literals' contents and its inline `mod tests { .. }`.
fn production(src: &str) -> String {
    let mut code = mask(src).code;
    if let Some(at) = code.find("mod tests {") {
        let end = closing_brace(&code, at + "mod tests ".len()).unwrap_or(code.len() - 1);
        code.replace_range(at..=end, &" ".repeat(end + 1 - at));
    }
    code
}

/// The modules of `modules` other than `own` that `code` names from the crate's root or from its
/// parent: `crate::<m>`, `super::<m>`, or `<m>` inside a `crate::{ .. }` or `super::{ .. }` group.
fn siblings_named(code: &str, own: &str, modules: &[String]) -> Vec<String> {
    let mut groups = String::new();
    for head in ["crate::{", "super::{"] {
        for (at, _) in code.match_indices(head) {
            let open = at + head.len() - 1;
            groups.push_str(&code[open..closing_brace(code, open).unwrap_or(code.len() - 1)]);
        }
    }
    let named = |m: &String| ["crate::", "super::"].iter().any(|p| find_word(code, &format!("{p}{m}")).is_some());
    modules.iter().filter(|m| *m != own && (named(m) || find_word(&groups, m).is_some())).cloned().collect()
}

/// The lines of a family's `lib.rs` that are not a `pub mod <leaf>;`, an attribute or a comment.
/// A `pub use media::Players;` there would let `battery.rs` write `crate::Players`.
fn beyond_modules(lib: &str) -> Vec<String> {
    let leaf = |l: &str| {
        let name = l.strip_prefix("pub mod ").and_then(|l| l.strip_suffix(';'));
        name.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    };
    let allowed = |l: &str| l.is_empty() || l.starts_with("//") || l.starts_with('#') || leaf(l);
    lib.lines().map(str::trim).filter(|l| !allowed(l)).map(str::to_string).collect()
}

/// The glob imports of the crate's root or of the parent in `code`: after `use crate::*;` a bare
/// `media::view(..)` names a sibling that `siblings_named` cannot see.
fn globs(code: &str) -> Vec<&'static str> {
    // Inside a `crate::{ .. }` group a glob of the root is a `*` item of the group's first level.
    let grouped = |head: &str| {
        code.match_indices(head).any(|(at, _)| {
            let open = at + head.len() - 1;
            let (mut depth, mut prev) = (0usize, ' ');
            code[open..=closing_brace(code, open).unwrap_or(code.len() - 1)].chars().any(|c| {
                depth = match c {
                    '{' => depth + 1,
                    '}' => depth.saturating_sub(1),
                    _ => depth,
                };
                let glob = c == '*' && depth == 1 && (prev == '{' || prev == ',');
                if !c.is_whitespace() {
                    prev = c;
                }
                glob
            })
        })
    };
    [("crate::*", "crate::{"), ("super::*", "super::{")]
        .into_iter()
        .filter(|(g, head)| code.contains(g) || grouped(head))
        .map(|(g, _)| g)
        .collect()
}

#[test]
fn the_leaves_of_a_family_crate_name_no_sibling() {
    for krate in FAMILIES {
        let src = root().join("crates").join(krate).join("src");
        let lib = read(&src.join("lib.rs"));
        let modules = modules(&lib);
        assert!(modules.len() >= 2, "{krate} is a family: {modules:?}");
        assert_eq!(beyond_modules(&lib), Vec::<String>::new(), "{krate}/lib.rs holds its leaves' `pub mod` lines and nothing else");
        let mut found = Vec::new();
        for file in rust_files(&src) {
            let rel = file.strip_prefix(&src).expect("under src").to_string_lossy().into_owned();
            if rel == "lib.rs" || is_test_file(&rel) {
                continue;
            }
            let own = rel.split(['/', '.']).next().expect("a name");
            let code = production(&read(&file));
            found.extend(siblings_named(&code, own, &modules).into_iter().map(|m| format!("{krate}/{rel} names {m}")));
            found.extend(globs(&code).into_iter().map(|g| format!("{krate}/{rel} imports {g}")));
        }
        assert_eq!(found, Vec::<String>::new(), "a leaf names the leaf beside it: ask through the daemon's glue");
    }
    // The canary: a leaf that names two siblings, written out and in a group, and is allowed its
    // own module, a comment and its tests.
    let modules: Vec<String> = ["battery", "media", "osd", "privacy"].map(String::from).to_vec();
    let canary = "use crate::battery::Alert;\nuse crate::{media::Players, width};\nfn f() { super::battery::own(); }\n\
                  // crate::osd in a comment\n#[cfg(test)]\nmod tests { use crate::privacy::Privacy; }\n";
    assert_eq!(siblings_named(&production(canary), "battery", &modules), ["media"]);
    assert_eq!(siblings_named(&production("fn f() { super::osd::level(); }"), "battery", &modules), ["osd"]);
    assert_eq!(siblings_named(&production(canary), "media", &modules), ["battery"]);
    // A root that re-exports a leaf's item, or declares anything but a public leaf, is refused.
    let lib =
        "//! The family.\n#![allow(dead_code)]\npub mod battery;\npub mod media;\n\npub use media::Players;\nmod hidden;\npub mod a::b;\n";
    assert_eq!(beyond_modules(lib), ["pub use media::Players;", "mod hidden;", "pub mod a::b;"]);
    assert_eq!(beyond_modules("//! Doc.\n#[cfg(test)]\npub mod osd;\n"), Vec::<String>::new());
    // A glob of the root or of the parent, alone or in a group; the tests' `use super::*` is allowed.
    assert_eq!(globs(&production("use crate::*;\nfn f() { media::view(); }")), ["crate::*"]);
    assert_eq!(globs(&production("use super::*;\nfn f() { osd::level(); }")), ["super::*"]);
    assert_eq!(globs(&production("use crate::{battery::Alert, *};")), ["crate::*"]);
    assert_eq!(globs(&production("use super::{*, battery::Alert};")), ["super::*"]);
    assert_eq!(
        globs(&production("use crate::battery::{self, *};\nfn f() -> u8 { 2 * 3 }\n#[cfg(test)]\nmod tests { use super::*; }\n")),
        Vec::<&str>::new()
    );
}
