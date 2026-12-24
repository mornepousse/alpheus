//! One important type per file. A type is important when it has an inherent `impl` in its file or
//! its declaration is longer than 15 lines; a file declares one, named for it, and a small type
//! may share the module's `types.rs`. A file with several is listed with the number of important
//! types beyond the first and only shrinks. Whether the one type's file is named after it, and
//! whether a long free function sits beside it, stay review rules: a name is not reliably
//! countable. Not seen: a type inside an inline module or a function, a trait or a union. See
//! docs/STYLE.md, rule 3.

use super::functions::{close_of, is_ident};
use super::listed::{Found, compare};
use super::{all_production_files, production_view};
use std::fmt::Write as _;

#[path = "type_files_lists.rs"]
mod lists;
use lists::CROWDED;

/// A declaration of this many lines or more is important even without an `impl`.
const LONG_TYPE: usize = 16;
/// A file declares at most one important type (so none beyond the first).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;

/// The important types of a file's production code, by name.
pub fn important_types(text: &str) -> Vec<String> {
    let view = production_view(text);
    let b = view.as_bytes();
    let depth = depth_per_line(&view);
    let mut declared = Vec::new();
    let mut impls = Vec::new();
    let mut offset = 0;
    for (n, line) in view.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += line.len();
        if depth[n] != 0 {
            continue;
        }
        let rest = without_visibility(line.trim_end());
        if let Some(name) = rest.strip_prefix("struct ").or_else(|| rest.strip_prefix("enum ")) {
            let name: String = name.chars().take_while(|c| is_ident(*c as u8)).collect();
            declared.push((name, lines_of_declaration(b, start)));
        } else if let Some(name) = rest.strip_prefix("impl").and_then(inherent_target) {
            impls.push(name);
        }
    }
    declared.into_iter().filter(|(name, lines)| *lines >= LONG_TYPE || impls.contains(name)).map(|(name, _)| name).collect()
}

fn without_visibility(line: &str) -> &str {
    let Some(r) = line.strip_prefix("pub") else { return line };
    r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start()
}

/// The first type an `impl` names: `impl Name {`, `impl<T> Name<T> {`. A trait impl names its
/// trait first (`impl Default for B`), which is no declared type, so it counts for nothing.
fn inherent_target(after_impl: &str) -> Option<String> {
    let header = after_impl.split('{').next()?;
    let mut rest = header.trim_start();
    if rest.starts_with('<') {
        let mut depth = 0;
        let end = rest.find(|c| {
            depth += i32::from(c == '<') - i32::from(c == '>');
            depth == 0
        })?;
        rest = rest[end + 1..].trim_start();
    }
    let name: String = rest.chars().take_while(|c| is_ident(*c as u8)).collect();
    (!name.is_empty()).then_some(name)
}

/// The brace depth at the start of each line.
fn depth_per_line(view: &str) -> Vec<usize> {
    let mut depth = 0usize;
    view.lines()
        .map(|line| {
            let here = depth;
            depth = (depth + line.matches('{').count()).saturating_sub(line.matches('}').count());
            here
        })
        .collect()
}

/// The lines from a declaration's first line to its closing brace or its `;`.
fn lines_of_declaration(b: &[u8], start: usize) -> usize {
    let end = b[start..].iter().position(|c| matches!(c, b'{' | b';')).map_or(b.len(), |i| start + i);
    let end = if b.get(end) == Some(&b'{') { close_of(b, end) } else { end };
    1 + b[start..end.min(b.len())].iter().filter(|c| **c == b'\n').count()
}

fn measured() -> Found {
    all_production_files()
        .iter()
        .map(|(rel, text)| (rel.clone(), important_types(text).len().saturating_sub(1)))
        .filter(|(_, n)| *n > CEILING)
        .collect()
}

#[test]
fn a_file_declares_one_important_type() {
    let (over, _) = compare(&measured(), CROWDED, &[], CEILING, SLACK, "give each important type a file named after it");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_crowded_file_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), CROWDED, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_type_with_an_inherent_impl_or_a_long_body_is_important() {
    let text = "pub struct A;\nimpl A {\n    fn f(&self) {}\n}\nstruct B;\nimpl Default for B {\n}\nenum C {\n    X,\n}\npub(crate) struct D<T> {\n    t: T,\n}\nimpl<T> D<T> {\n}\n";
    assert_eq!(important_types(text), ["A", "D"]);
}

#[test]
fn an_unindented_type_inside_a_module_is_not_at_the_top_level() {
    assert!(important_types("mod inner {\nstruct X;\nimpl X {}\n}\n").is_empty());
}

#[test]
fn sixteen_lines_make_a_type_important_and_fifteen_do_not() {
    let body = |n: usize| {
        (0..n).fold(String::new(), |mut out, i| {
            let _ = writeln!(out, "    f{i}: u8,");
            out
        })
    };
    assert_eq!(important_types(&format!("struct S {{\n{}}}\n", body(14))), ["S"]);
    assert!(important_types(&format!("struct S {{\n{}}}\n", body(13))).is_empty());
}

#[test]
fn a_long_data_type_is_important_alone() {
    let fields: String = (0..16).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "    f{i}: u8,");
        out
    });
    assert_eq!(important_types(&format!("struct Big {{\n{fields}}}\nstruct Small {{\n    a: u8,\n}}\n")), ["Big"]);
}

#[test]
fn a_type_in_a_function_a_comment_or_a_test_module_is_not_read() {
    let text =
        "fn f() {\n    struct L;\n    impl L {}\n}\n// struct M;\nstruct N;\n#[cfg(test)]\nmod tests {\n    struct T;\n    impl T {}\n}\n";
    assert!(important_types(text).is_empty());
}
