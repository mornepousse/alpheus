//! F7: every test target that holds `#[ignore]` tests has a line in `tests/ignored.sh`.

use super::helpers::{files_with, root};
use std::collections::BTreeSet;
use std::path::Path;

/// The attribute, written in two pieces so this file does not hold it itself.
const IGNORE: &str = concat!("#[ign", "ore");

/// The `(crate, target)` of every target of `crates/` holding an `#[ignore` outside comments: a
/// top-level `tests/<name>.rs` (with the files of its `tests/<name>/` folder), a `tests/<name>/main.rs`
/// (with the rest of that folder), or `lib` when a file
/// of `src` does.
pub fn ignored_targets(crates: &Path) -> BTreeSet<(String, String)> {
    let holds = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| super::code::without_comments(&t).contains(IGNORE));
    let mut out = BTreeSet::new();
    let Ok(dirs) = std::fs::read_dir(crates) else { return out };
    for dir in dirs.flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        if files_with(&dir.path().join("src"), "rs").iter().any(|p| holds(p)) {
            out.insert((name.clone(), "lib".to_string()));
        }
        for target in files_with(&dir.path().join("tests"), "rs") {
            let rel = target.strip_prefix(dir.path().join("tests")).expect("below tests/");
            // A target is `tests/<name>.rs` or cargo's folder layout, `tests/<name>/main.rs`.
            let stem = match rel.components().count() {
                1 => rel.file_stem().expect("a stem").to_string_lossy().into_owned(),
                2 if rel.file_name().is_some_and(|n| n == "main.rs") => rel.parent().expect("a folder").to_string_lossy().into_owned(),
                _ => continue,
            };
            let own = files_with(&dir.path().join("tests").join(&stem), "rs");
            if holds(&target) || own.iter().any(|p| holds(p)) {
                out.insert((name.clone(), stem));
            }
        }
    }
    out
}

/// The `(crate, target)` lines of the recipe's table (between `<<'TABLE'` and `TABLE`).
pub fn listed(script: &str) -> BTreeSet<(String, String)> {
    script
        .lines()
        .skip_while(|l| !l.contains("<<'TABLE'"))
        .skip(1)
        .take_while(|l| l.trim() != "TABLE")
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.to_string(), w.next()?.to_string()))
        })
        .collect()
}

#[test]
fn ignored_suites_are_listed() {
    let root = root();
    let script = std::fs::read_to_string(root.join("tests/ignored.sh")).expect("tests/ignored.sh");
    let targets = ignored_targets(&root.join("crates"));
    assert!(targets.len() >= 20, "the ignored targets were not found ({targets:?})");
    let listed = listed(&script);
    let missing: Vec<_> = targets.difference(&listed).collect();
    assert!(missing.is_empty(), "tests/ignored.sh has no line for {missing:?}");
    let stale: Vec<_> = listed.difference(&targets).collect();
    assert!(stale.is_empty(), "tests/ignored.sh lists targets that hold no ignored test: {stale:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("alpheus-durability-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, text) in files {
            let p = dir.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        dir
    }

    fn pair(c: &str, t: &str) -> (String, String) {
        (c.to_string(), t.to_string())
    }

    #[test]
    fn a_target_its_folder_and_a_unit_test_are_found() {
        let d = tree(
            "ignored",
            &[
                ("a/tests/one.rs", &format!("#[test]\n{IGNORE} = \"x\"]\nfn t() {{}}")),
                ("a/tests/two.rs", &format!("mod two;\n// {IGNORE}] in a comment\n")),
                ("a/tests/two/part.rs", &format!("{IGNORE}]\nfn t() {{}}")),
                ("a/tests/three.rs", "fn t() {}"),
                ("a/tests/sub/deep.rs", &format!("{IGNORE}]\nfn t() {{}}")),
                ("b/src/x.rs", &format!("{IGNORE}]\nfn t() {{}}")),
                ("b/tests/plain.rs", &format!("// {IGNORE}]\nfn t() {{}}")),
            ],
        );
        let found = ignored_targets(&d);
        assert_eq!(found, BTreeSet::from([pair("a", "one"), pair("a", "two"), pair("b", "lib")]));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_the_table_lines_count() {
        let script = "# a header line\n# alpheus-daemon memory mentioned in prose\ntable() {\ncat <<'TABLE'\na one debug - - -\nb lib release 1 - -\nTABLE\n}\necho c two\n";
        assert_eq!(listed(script), BTreeSet::from([pair("a", "one"), pair("b", "lib")]));
    }
}
