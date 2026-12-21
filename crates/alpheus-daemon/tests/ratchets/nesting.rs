//! How deep a function's code is indented: a function nests at most 4 blocks deep. A block is
//! any `{ … }` (an `if`, a loop, a `match`, a match arm's block, a closure, a `unsafe` block), and
//! a line's depth is the brace depth at the start of the line, below the function's own body
//! (statements of the body itself are depth 0). That is what the reader sees as indentation: a
//! `match` is one level and the block of an arm is the next; a struct literal or a closure that
//! opens and closes on one line adds nothing, and parentheses, brackets and method chains add
//! nothing either. A line that begins with `}` sits at its opener's depth. A function over the
//! ceiling today is listed at its depth and only shrinks; a new one fails and is cut into named
//! steps. See docs/STYLE.md, rule 2.

use super::functions::spans;
use super::listed::{Found, compare};
use super::{all_production_files, production_view};

#[path = "nesting_lists.rs"]
mod lists;
use lists::DEEP;

/// A function nests at most this many blocks below its body.
const CEILING: usize = 4;
/// A listed depth may sit this far above the real one (none: depths are small and exact).
const SLACK: usize = 0;

/// The deepest line of every function of a file, in order of appearance: (name, depth).
pub fn depths(text: &str) -> Vec<(String, usize)> {
    let view = production_view(text);
    let b = view.as_bytes();
    let before = depth_before(b);
    spans(&view)
        .into_iter()
        .map(|f| {
            let base = before[f.open] + 1;
            let mut deepest = 0;
            for (at, _) in view[f.open..f.close].match_indices('\n') {
                let line = f.open + at + 1;
                let Some(first) = b[line..f.close].iter().position(|c| !c.is_ascii_whitespace()).map(|p| line + p) else { continue };
                if b[line..first].contains(&b'\n') {
                    continue;
                }
                let depth = before[first] - usize::from(b[first] == b'}');
                deepest = deepest.max(depth.saturating_sub(base));
            }
            (view[f.name_start..f.name_end].to_string(), deepest)
        })
        .collect()
}

/// The brace depth before each byte.
fn depth_before(b: &[u8]) -> Vec<usize> {
    let mut depth = 0usize;
    b.iter()
        .map(|c| {
            let here = depth;
            match c {
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            here
        })
        .collect()
}

/// A file's functions over the ceiling, keyed `path::name`, and `path::name#2`, `#3` for a later
/// function of the same name.
fn keyed(rel: &str, functions: Vec<(String, usize)>) -> Found {
    let mut seen = std::collections::HashMap::new();
    let mut found = Vec::new();
    for (name, n) in functions {
        let count = seen.entry(name.clone()).and_modify(|c| *c += 1).or_insert(1);
        if n > CEILING {
            found.push((if *count == 1 { format!("{rel}::{name}") } else { format!("{rel}::{name}#{count}") }, n));
        }
    }
    found
}

fn measured() -> Found {
    all_production_files().iter().flat_map(|(rel, text)| keyed(rel, depths(text))).collect()
}

#[test]
fn no_function_nests_deeper_than_the_ceiling() {
    let advice = "extract a named step: the inner block becomes a function with a name that says what it does";
    let (over, _) = compare(&measured(), DEEP, &[], CEILING, SLACK, advice);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_nesting_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), DEEP, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn depth_is_the_indentation_below_the_body() {
    let text = "fn flat() {\n    let a = Foo { x: 1 };\n    let b = v.iter().map(|x| { x }).count();\n}\nfn deep() {\n    if a {\n        for x in y {\n            match x {\n                A => {\n                    z();\n                }\n            }\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("flat".to_string(), 0), ("deep".to_string(), 4)]);
}

#[test]
fn a_closing_brace_sits_at_its_openers_depth() {
    let text = "fn e() {\n    if a {\n        if b {\n            if c {\n                if d {\n                }\n            }\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("e".to_string(), 3)]);
}

#[test]
fn a_brace_in_a_string_a_comment_or_a_test_item_adds_no_depth() {
    let text = "fn a() {\n    let s = \"{{{{{\";\n    // {{{{{\n    if x {\n        y();\n    }\n}\n#[cfg(test)]\nmod tests {\n    fn t() { if a { if b { if c { if d { if e {\n e(); } } } } } }\n}\n";
    assert_eq!(depths(text), [("a".to_string(), 1)]);
}

#[test]
fn two_functions_of_one_name_are_two_measures() {
    let text = "fn a() {\n}\nfn a() {\n    if x {\n        y();\n    }\n}\n";
    assert_eq!(depths(text), [("a".to_string(), 0), ("a".to_string(), 1)]);
    let deep = vec![("a".to_string(), 5), ("b".to_string(), 5), ("a".to_string(), 6)];
    assert_eq!(keyed("f.rs", deep), [("f.rs::a".to_string(), 5), ("f.rs::b".to_string(), 5), ("f.rs::a#2".to_string(), 6)]);
}

#[test]
fn a_method_in_an_impl_is_measured_from_its_own_body() {
    let text = "impl A {\n    fn m(&self) {\n        if a {\n            b();\n        } else {\n            c();\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("m".to_string(), 1)]);
}
