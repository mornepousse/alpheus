//! Where a module's tests sit. A small `#[cfg(test)] mod tests` ends the file it tests; a folder
//! module (`x/mod.rs`) has `x/tests.rs`, a subject's `x/<subject>_tests.rs` (declared from its
//! `mod.rs`) or a `x/tests/` folder. Never a file `x.rs` beside a folder `x/` that holds its
//! tests (`quick/app.rs` and `quick/app/tests.rs`): a folder named like a file suggests code. Such
//! a module becomes a folder (`x/mod.rs`, `x/tests.rs`), or its tests are `x_tests.rs` in the
//! parent folder. A `#[path = "..tests.rs"]` on a file module says the same thing less plainly and
//! is listed too. Each offender is listed with its number of test files (a `tests/` folder counts
//! once; a `#[path]` is 1) and only shrinks. See docs/STYLE.md, rule 8.

#[path = "test_layout_lists.rs"]
mod lists;
use super::listed::{Found, compare};
use super::{all_source_files, blanked};
use lists::MISPLACED;

/// A file has no such folder of tests (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;
/// The advice a failure gives.
const ADVICE: &str = "make the module a folder (`x/mod.rs`, `x/tests.rs`), or name the tests `x_tests.rs` beside it";

/// Whether a file name is a test file.
fn is_test_name(name: &str) -> bool {
    name == "tests.rs" || name.ends_with("_tests.rs")
}

/// The files `x.rs` of a list of workspace paths that have a folder `x/` holding test files
/// (`tests.rs`, `*_tests.rs` directly in it, or a `tests/` folder), each with its count.
pub fn sibling_folders(paths: &[&str]) -> Found {
    let mut found: Found = Vec::new();
    for path in paths {
        let Some((dir, name)) = path.rsplit_once('/') else { continue };
        let Some(stem) = name.strip_suffix(".rs") else { continue };
        if matches!(stem, "mod" | "lib" | "main") || is_test_name(name) {
            continue;
        }
        let folder = format!("{dir}/{stem}/");
        let mut tests: Vec<&str> = Vec::new();
        for other in paths {
            let Some(inside) = other.strip_prefix(folder.as_str()) else { continue };
            let first = inside.split('/').next().unwrap_or("");
            let counted = if inside.contains('/') { first == "tests" } else { is_test_name(inside) };
            if counted && !tests.contains(&first) {
                tests.push(first);
            }
        }
        if !tests.is_empty() {
            found.push((path.to_string(), tests.len()));
        }
    }
    found
}

/// A file that names a test file in a `#[path = ".."]` attribute: one entry per such file.
pub fn path_to_tests(text: &str) -> usize {
    let view = blanked(text);
    view.match_indices("#[path").filter(|(at, _)| text[*at..].lines().next().is_some_and(|l| l.contains("tests.rs\"]"))).count()
}

fn measured() -> Found {
    let files = all_source_files();
    let paths: Vec<&str> = files.iter().map(|(rel, _)| rel.as_str()).collect();
    let mut found = sibling_folders(&paths);
    for (rel, text) in files {
        let n = path_to_tests(text);
        if n > 0 && !is_test_name(rel.rsplit('/').next().unwrap_or("")) {
            found.push((format!("{rel}#path"), n));
        }
    }
    found
}

#[test]
fn a_file_has_no_sibling_folder_of_tests() {
    let (over, _) = compare(&measured(), MISPLACED, &[], CEILING, SLACK, ADVICE);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_misplaced_tests_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), MISPLACED, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_folder_of_tests_beside_its_file_is_misplaced() {
    let paths = [
        "a/x.rs",
        "a/x/tests.rs",
        "a/x/other.rs",
        "a/y/mod.rs",
        "a/y/tests.rs",
        "a/z.rs",
        "a/z/tests/one.rs",
        "a/z/tests/two.rs",
        "a/z/sub_tests.rs",
    ];
    assert_eq!(sibling_folders(&paths), [("a/x.rs".to_string(), 1), ("a/z.rs".to_string(), 2)]);
}

#[test]
fn a_folder_module_and_a_subject_file_of_the_parent_are_the_allowed_shapes() {
    let paths = [
        "a/mod.rs",
        "a/tests.rs",
        "a/b/mod.rs",
        "a/b/tests.rs",
        "a/b/state_tests.rs",
        "a/c.rs",
        "a/c_tests.rs",
        "a/d/mod.rs",
        "a/d/tests/one.rs",
    ];
    assert!(sibling_folders(&paths).is_empty());
}

#[test]
fn a_path_attribute_to_a_test_file_is_counted() {
    assert_eq!(path_to_tests("#[cfg(test)]\n#[path = \"verb_tests.rs\"]\nmod tests;\n"), 1);
    assert_eq!(path_to_tests("// #[path = \"x_tests.rs\"]\n#[path = \"shared.rs\"]\nmod m;\n"), 0);
}
