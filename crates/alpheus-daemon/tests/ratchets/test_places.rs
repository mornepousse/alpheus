//! Where `#[test]` may be. In a file named `tests.rs` or `*_tests.rs`, in a file under a `tests/`
//! folder, or in an inline module named `tests` at the foot of a production file (at most 80
//! lines, `inline_tests.rs`). A `#[test]` anywhere else (a production file outside its test
//! module, a test module of another name such as `session` or `fake_tests_x`) is listed with its
//! count and only goes down. Test support that holds no `#[test]` (a `fake` module) is not
//! counted. See docs/STYLE.md, rule 8.

use super::inline_tests::inline_modules;
use super::listed::{Found, compare};
use super::{all_source_files, blanked, test_gated};

/// No file has a `#[test]` out of place (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;
/// The advice a failure gives.
const ADVICE: &str =
    "put the tests in `mod tests` at the foot of the file, a folder's `tests.rs`, a `<subject>_tests.rs`, or a `tests/` folder";

/// Files with a `#[test]` out of place (workspace path, tests).
const STRAYS: &[(&str, usize)] = &[
    ("crates/alpheus-common/src/exec/system.rs", 1),
    ("crates/alpheus-common/src/launcher_ipc/decode.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/matching/symbol_timing.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/view/renders.rs", 1),
    ("crates/alpheus-daemon/src/painter/doc_renders.rs", 1),
    ("crates/alpheus-session-bus/src/session_bus/host/mod.rs", 10),
];

/// Whether a file is a test file by its name or place.
fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or("");
    name == "tests.rs" || name.ends_with("_tests.rs") || rel.contains("/tests/")
}

/// The `#[test]` attributes out of place in a file's text: all of them in a file that is not a test
/// file, outside the inline test modules; those inside an inline module not named `tests`.
pub fn out_of_place(rel: &str, text: &str) -> usize {
    let view = blanked(&test_gated(text));
    let modules = inline_modules(&view);
    let count = |from: usize, to: usize| view[from..to].matches("#[test]").count();
    let named_tests = |from: usize, to: usize| {
        let at = from + view[from..to].find("mod ").unwrap_or(0) + 4;
        view[at..].trim_start().starts_with("tests")
            && !view[at..].trim_start()["tests".len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
    };
    let inside: usize = modules.iter().filter(|(from, to)| !named_tests(*from, *to)).map(|(from, to)| count(*from, *to)).sum();
    if is_test_file(rel) {
        return inside;
    }
    let in_modules: usize = modules.iter().map(|(from, to)| count(*from, *to)).sum();
    count(0, view.len()) - in_modules + inside
}

fn measured() -> Found {
    all_source_files().iter().map(|(rel, text)| (rel.clone(), out_of_place(rel, text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn no_test_comes_to_sit_out_of_place() {
    let (over, _) = compare(&measured(), STRAYS, &[], CEILING, SLACK, ADVICE);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_stray_test_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), STRAYS, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_test_in_a_module_named_tests_or_in_a_test_file_is_in_place() {
    assert_eq!(out_of_place("a/x.rs", "fn f() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"), 0);
    assert_eq!(out_of_place("a/tests.rs", "#[test]\nfn t() {}\n"), 0);
    assert_eq!(out_of_place("a/x_tests.rs", "#[test]\nfn t() {}\n"), 0);
    assert_eq!(out_of_place("a/tests/one.rs", "#[test]\nfn t() {}\n"), 0);
}

#[test]
fn a_test_anywhere_else_is_out_of_place() {
    assert_eq!(out_of_place("a/x.rs", "#[test]\nfn t() {}\n"), 1);
    assert_eq!(out_of_place("a/x.rs", "#[cfg(test)]\nmod session {\n    #[test]\n    fn t() {}\n    #[test]\n    fn u() {}\n}\n"), 2);
    assert_eq!(out_of_place("a/x.rs", "#[cfg(test)]\nmod tests_more {\n    #[test]\n    fn t() {}\n}\n"), 1);
    assert_eq!(out_of_place("a/tests.rs", "#[cfg(test)]\nmod inner {\n    #[test]\n    fn t() {}\n}\n"), 1);
}

#[test]
fn a_fake_module_without_a_test_and_a_commented_test_are_not_counted() {
    assert_eq!(out_of_place("a/x.rs", "#[cfg(test)]\nmod fake {\n    fn f() {}\n}\n// #[test]\n"), 0);
}
