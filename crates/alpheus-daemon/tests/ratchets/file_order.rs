//! The order of a file: constants and statics at the top, before the first function or `impl`,
//! and the inline test module, when there is one, the last item. A file that breaks it is listed
//! with its number of breaks (each constant below a function or `impl`, plus one when something
//! follows the first inline test module) and only shrinks. A `const _: () = assert!(..)` may sit
//! after its type. Not seen: items inside inline non-test modules, only the file's top level; a
//! `#[cfg(test)]` item that is not a module. See docs/STYLE.md, rule 1.

use super::inline_tests::inline_modules;
use super::listed::{Found, compare};
use super::{all_production_files, blanked, test_gated};

#[path = "file_order_lists.rs"]
mod lists;
use lists::OUT_OF_ORDER;

/// A file breaks the order this many times (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;

/// What a top-level line starts, when it starts an item.
#[derive(PartialEq)]
enum Item {
    Const,
    Logic,
    Other,
}

fn item_of(line: &str) -> Option<Item> {
    if line.starts_with(|c: char| c.is_whitespace() || c == '}' || c == '#' || c == ')' || c == '/') {
        return None;
    }
    let mut rest = line;
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    let words: Vec<&str> = rest.split_whitespace().take(3).collect();
    let word = |i: usize| words.get(i).copied().unwrap_or("");
    let is_fn = |w: &str| matches!(w, "fn" | "async" | "unsafe" | "extern");
    Some(match word(0) {
        "const" if word(1).trim_end_matches(':') == "_" => Item::Other,
        "const" | "static" if word(1) != "fn" && !(word(1) == "unsafe" && word(2) == "fn") => Item::Const,
        "const" | "impl" | "fn" => Item::Logic,
        w if is_fn(w) => Item::Logic,
        _ => Item::Other,
    })
}

/// The number of breaks of the order in a file's text.
pub fn breaks(text: &str) -> usize {
    let mut view = blanked(&test_gated(text)).into_bytes();
    let tests = inline_modules(&String::from_utf8_lossy(&view));
    let first_test = tests.iter().map(|t| t.0).min();
    let mut broken = 0;
    for (start, end) in &tests {
        view[*start..*end].fill(b' ');
    }
    if let Some(at) = first_test {
        broken += usize::from(view[at..].iter().any(|c| !c.is_ascii_whitespace()));
    }
    let view = String::from_utf8_lossy(&view).into_owned();
    let mut depth = 0i32;
    let mut seen_logic = false;
    for line in view.lines() {
        if depth == 0 {
            match item_of(line) {
                Some(Item::Logic) => seen_logic = true,
                Some(Item::Const) if seen_logic => broken += 1,
                _ => {}
            }
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    broken
}

fn measured() -> Found {
    all_production_files().iter().map(|(rel, text)| (rel.clone(), breaks(text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn no_file_comes_to_break_the_order() {
    let (over, _) = compare(&measured(), OUT_OF_ORDER, &[], CEILING, SLACK, "constants first, the inline tests last");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_order_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), OUT_OF_ORDER, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_constant_after_a_function_or_an_impl_is_a_break() {
    assert_eq!(breaks("const A: u8 = 1;\nstatic B: u8 = 2;\nfn f() {}\n"), 0);
    assert_eq!(breaks("fn f() {}\nconst A: u8 = 1;\n"), 1);
    assert_eq!(breaks("impl X {\n    const IN: u8 = 1;\n}\nconst A: u8 = 1;\npub(crate) static B: u8 = 2;\n"), 2);
    assert_eq!(breaks("fn f() {\n    const LOCAL: u8 = 1;\n}\nconst fn g() {}\n"), 0);
}

#[test]
fn a_const_underscore_assertion_may_follow_its_type() {
    assert_eq!(breaks("struct S;\nimpl S {}\nconst _: () = assert!(true);\n"), 0);
}

#[test]
fn a_fake_gated_by_any_test_counts_as_test_code() {
    assert_eq!(breaks("fn f() {}\n#[cfg(any(test, feature = \"testing\"))]\nmod fake {\n}\nfn g() {}\n"), 1);
}

#[test]
fn a_comment_or_a_string_never_counts_as_an_item() {
    assert_eq!(breaks("fn f() {\n    let s = \"\n const X: u8 = 1;\n\";\n}\n// fn g() {}\nconst A: u8 = 1;\n"), 1);
    assert_eq!(breaks("// fn g() {}\nconst A: u8 = 1;\n"), 0);
}

#[test]
fn the_inline_test_module_must_be_last() {
    assert_eq!(breaks("fn f() {}\n#[cfg(test)]\nmod tests {\n    const T: u8 = 1;\n}\n"), 0);
    assert_eq!(breaks("#[cfg(test)]\nmod tests {\n}\nfn f() {}\n"), 1);
    assert_eq!(breaks("#[cfg(test)]\nmod tests {\n}\n#[cfg(test)]\nmod more {\n}\n"), 0);
}
