//! No `#[path = ".."]` on a module: a module is the file or folder its name says (`mod x;` is
//! `x.rs` or `x/mod.rs`), so a reader finds it without reading an attribute, and a tool that
//! follows the module tree finds it too. A use today is listed with its count and only goes down,
//! to 0. See docs/STYLE.md, rule 8.

use super::listed::{Found, compare};
use super::{all_source_files, blanked, test_gated};

/// No file carries a `#[path]` (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;
/// The advice a failure gives.
const ADVICE: &str = "name the module for its file (`mod x;` for `x.rs` or `x/mod.rs`), or move the file";

/// Files with a `#[path]` on a module (workspace path, uses).
const PATHS: &[(&str, usize)] = &[("crates/alpheus-daemon/src/popup/verb.rs", 1), ("crates/alpheus-daemon/src/sources/dbus/mod.rs", 1)];

/// The `#[path = ..]` attributes of a text, comments and strings left out.
pub fn path_attributes(text: &str) -> usize {
    blanked(&test_gated(text)).matches("#[path").count()
}

fn measured() -> Found {
    all_source_files().iter().map(|(rel, text)| (rel.clone(), path_attributes(text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn no_module_comes_to_carry_a_path_attribute() {
    let (over, _) = compare(&measured(), PATHS, &[], CEILING, SLACK, ADVICE);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_path_attribute_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), PATHS, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_path_attribute_is_counted_in_code_only() {
    assert_eq!(path_attributes("#[cfg(test)]\n#[path = \"verb_tests.rs\"]\nmod tests;\n#[path = \"b.rs\"]\nmod b;\n"), 2);
    assert_eq!(path_attributes("// #[path = \"x.rs\"]\nlet s = \"#[path = 1]\";\n"), 0);
}
