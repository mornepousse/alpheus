//! Leaves that share a crate stay leaves. The pure halves of wave C's small leaves are one to four
//! files each, too few for a crate each (the daemon's guards ask five files of a moved crate), so
//! they move by family: `alpheus-popups` and `alpheus-status`, one top-level module per leaf. The
//! edge test sees one crate there; this one keeps a leaf from naming the leaf beside it.

use crate::source::{closing_brace, find_word, is_test_file, mask, read, root, rust_files};

/// The crates that hold several leaves, one per top-level module.
const FAMILIES: &[&str] = &["alpheus-popups", "alpheus-status"];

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

#[test]
fn the_leaves_of_a_family_crate_name_no_sibling() {
    for krate in FAMILIES {
        let src = root().join("crates").join(krate).join("src");
        let modules = modules(&read(&src.join("lib.rs")));
        assert!(modules.len() >= 2, "{krate} is a family: {modules:?}");
        let mut found = Vec::new();
        for file in rust_files(&src) {
            let rel = file.strip_prefix(&src).expect("under src").to_string_lossy().into_owned();
            if rel == "lib.rs" || is_test_file(&rel) {
                continue;
            }
            let own = rel.split(['/', '.']).next().expect("a name");
            found.extend(siblings_named(&production(&read(&file)), own, &modules).into_iter().map(|m| format!("{krate}/{rel} names {m}")));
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
}
