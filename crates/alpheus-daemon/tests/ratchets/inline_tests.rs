//! The inline `#[cfg(test)] mod name { … }` of a production file holds at most 80 lines; past
//! that the tests live in `x/tests.rs`, `x/<subject>_tests.rs` or a `tests/` folder of a folder module,
//! or in `x_tests.rs` beside a file module (see `test_layout.rs`). A file over the ceiling today is
//! listed with the lines of its inline test modules and only shrinks. A module gated by
//! `cfg(any(test, ..))` counts as a test module. Not seen: a test module nested in another. See docs/STYLE.md, rule 8.

use super::listed::{Found, compare};
use super::{all_production_files, blanked, test_gated};

#[path = "inline_tests_lists.rs"]
mod lists;
use lists::OVER;

/// A file's inline test modules hold at most this many lines in all.
const CEILING: usize = 80;
/// A listed figure is exact (line counts do not drift).
const SLACK: usize = 0;

/// The inline test modules of a blanked text: the byte range from the `#[cfg(test)]` marker to
/// the closing brace of each. A `#[cfg(test)] mod name;` (a file of its own) and a `#[cfg(test)]`
/// function are not inline modules.
pub fn inline_modules(view: &str) -> Vec<(usize, usize)> {
    let b = view.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = view[from..].find("#[cfg(test)]").map(|i| from + i) {
        from = at + "#[cfg(test)]".len();
        let Some(start) = module_start(view, from) else { continue };
        let Some(open) = view[start..].find(['{', ';']).map(|i| start + i).filter(|i| b[*i] == b'{') else { continue };
        let close = super::functions::close_of(b, open);
        out.push((at, close + 1));
        from = close;
    }
    out
}

/// The lines of the inline test modules of a file, the `mod` line to its closing brace, summed.
pub fn inline_test_lines(text: &str) -> usize {
    let view = blanked(&test_gated(text));
    let b = view.as_bytes();
    inline_modules(&view)
        .into_iter()
        .map(|(at, end)| {
            let mod_line = at + view[at..].find("mod ").unwrap_or(0);
            1 + b[mod_line..end - 1].iter().filter(|c| **c == b'\n').count()
        })
        .sum()
}

/// Where the `mod` keyword of the item that follows an attribute sits, if the item is a module.
fn module_start(view: &str, mut at: usize) -> Option<usize> {
    let mut rest = view[at..].trim_start();
    while rest.starts_with("#[") {
        rest = rest[rest.find(']')? + 1..].trim_start();
    }
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix(|c| c == '(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    at = view.len() - rest.len();
    rest.starts_with("mod ").then_some(at)
}

fn measured() -> Found {
    all_production_files().iter().map(|(rel, text)| (rel.clone(), inline_test_lines(text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn a_file_s_inline_tests_hold_at_most_the_ceiling() {
    let (over, _) = compare(
        &measured(),
        OVER,
        &[],
        CEILING,
        SLACK,
        "a folder module keeps them in `x/tests.rs` or `x/<subject>_tests.rs`, a file module in `x_tests.rs` beside it (never `x/tests.rs` next to `x.rs`)",
    );
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_inline_test_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), OVER, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn an_inline_module_is_measured_from_its_mod_line_to_its_closing_brace() {
    let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    // } in a comment\n    fn t() { let s = \"}\"; }\n}\n#[cfg(test)]\nmod fake;\n#[cfg(test)]\nfn only_in_tests() {\n}\n#[cfg(test)]\npub(crate) mod more {\n}\n";
    assert_eq!(inline_test_lines(text), 4 + 2);
}
