//! Items more visible than they need to be. A struct field is private unless something outside
//! the type reads it: the ratchet counts every non-private field of each file's brace structs
//! (`pub`, `pub(crate)`, `pub(super)`, `pub(in ..)`). In the daemon's feature folders, outside a
//! feature's `mod.rs` (its public face), a bare `pub` item, methods included (fn, struct, enum,
//! const, static, type, trait), is `pub(super)` or `pub(crate)` at most: the ratchet counts them,
//! and a `pub(crate)` item is its target, not counted; a feature's own `mod.rs` keeps its freedom but
//! its bare `pub` items are counted in their own list. Not seen: tuple-struct fields, enum
//! variants' fields, `pub use` and `pub mod`, unions. Each file is listed with its count and only
//! shrinks; a type whose fields must stay public is an exception with its reason. See
//! docs/STYLE.md, rule 4.

use super::functions::{close_of, is_ident};
use super::listed::{Found, compare};
use super::{all_production_files, blanked, production_code_without_comments};

#[path = "visibility_lists.rs"]
mod lists;
use lists::{BARE_PUB, FACE_PUB, FEATURE_FIELDS, PUB_FIELDS, WIRE_FIELDS};

/// A file has no such field or item (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;
/// Where the feature rule applies.
const FEATURES: &str = "crates/alpheus-daemon/src/features/";

/// The non-private fields of the brace structs in a text, but the ones typed `crate::features::..`
/// (a feature's object held by `App`: `feature_fields` counts those; owner's decision, 2026-12-23).
pub fn pub_fields(text: &str) -> usize {
    fields_of(text, false)
}

/// The non-private fields typed `crate::features::..`, `Option<..>` and the like included.
pub fn feature_fields(text: &str) -> usize {
    fields_of(text, true)
}

fn fields_of(text: &str, features: bool) -> usize {
    let view = blanked(&production_code_without_comments(text));
    let b = view.as_bytes();
    let mut total = 0;
    for (at, _) in view.match_indices("struct ") {
        if at > 0 && is_ident(b[at - 1]) {
            continue;
        }
        let Some(end) = view[at..].find(['{', ';', '(']).map(|i| at + i).filter(|i| b[*i] == b'{') else { continue };
        let close = close_of(b, end);
        total += fields_in(&b[end + 1..close], features);
    }
    total
}

/// The `pub name:`, `pub(crate) name:` ... at the first level of a struct body, those typed
/// `crate::features::..` when `features`, the others when not.
fn fields_in(body: &[u8], features: bool) -> usize {
    let (mut depth, mut count) = (0usize, 0);
    for (i, c) in body.iter().enumerate() {
        match c {
            b'{' | b'(' | b'[' | b'<' => depth += 1,
            b'}' | b')' | b']' | b'>' => depth = depth.saturating_sub(1),
            b'p' if depth == 0
                && (body[i..].starts_with(b"pub ") || body[i..].starts_with(b"pub("))
                && (i == 0 || !is_ident(body[i - 1])) =>
            {
                let mut name = &body[i + 3..];
                if name.starts_with(b"(") {
                    name = name.iter().position(|c| *c == b')').map_or(&[][..], |p| &name[p + 1..]);
                }
                let name = &name[name.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
                let len = name.iter().take_while(|n| is_ident(**n)).count();
                let named = len > 0 && name[len..].starts_with(b":") && !name[len..].starts_with(b"::");
                count += usize::from(named && of_feature(&name[len + 1..]) == features);
            }
            _ => {}
        }
    }
    count
}

/// Whether a field's type (the text after its colon, up to the comma that ends it) names a feature.
fn of_feature(after_colon: &[u8]) -> bool {
    let mut depth = 0usize;
    let end = after_colon
        .iter()
        .position(|c| {
            match c {
                b'{' | b'(' | b'[' | b'<' => depth += 1,
                b'}' | b')' | b']' | b'>' => depth = depth.saturating_sub(1),
                _ => {}
            }
            *c == b',' && depth == 0
        })
        .unwrap_or(after_colon.len());
    after_colon[..end].windows(17).any(|w| w == b"crate::features::")
}

/// The lines that open a bare `pub` item.
pub fn bare_pub(text: &str) -> usize {
    const KINDS: [&str; 7] = ["fn", "struct", "enum", "const", "static", "type", "trait"];
    production_code_without_comments(text)
        .lines()
        .filter(|line| {
            let Some(rest) = line.trim_start().strip_prefix("pub ") else { return false };
            let mut words = rest.split_whitespace().skip_while(|w| matches!(*w, "async" | "unsafe" | "extern"));
            words.next().is_some_and(|w| KINDS.contains(&w.split(['<', '(']).next().unwrap_or(w)))
        })
        .count()
}

fn measured(count: impl Fn(&str, &str) -> usize) -> Found {
    all_production_files().iter().map(|(rel, text)| (rel.clone(), count(rel, text))).filter(|(_, n)| *n > CEILING).collect()
}

/// Folder modules inside a feature that were `mod.rs` files before every folder module became one
/// and hold bare `pub` items (`binds`, `nav`): they keep the face's freedom. `features/tools/mod.rs`
/// was one too and is not listed because it has none; the files that moved to `x/mod.rs` are not
/// exempt (their lists hold them).
const SUB_FACES: &[&str] =
    &["crates/alpheus-daemon/src/features/tools/binds/mod.rs", "crates/alpheus-daemon/src/features/tools/nav/mod.rs"];

/// A feature's own `mod.rs` (`features/<name>/mod.rs`) or one of `SUB_FACES`.
fn is_feature_face(rel: &str) -> bool {
    SUB_FACES.contains(&rel)
        || rel.strip_prefix(FEATURES).and_then(|rest| rest.strip_suffix("/mod.rs")).is_some_and(|name| !name.contains('/'))
}

fn feature_pub(rel: &str, text: &str) -> usize {
    if rel.starts_with(FEATURES) && !is_feature_face(rel) { bare_pub(text) } else { 0 }
}

/// A front door's own bare `pub` items (not its `pub use`): they are its API, so they are not
/// held to `pub(crate)`, but a front door that grows is a feature that leaks, so the count only goes down.
fn face_pub(rel: &str, text: &str) -> usize {
    if rel.starts_with(FEATURES) && is_feature_face(rel) { bare_pub(text) } else { 0 }
}

#[test]
fn no_struct_gets_a_new_public_field() {
    let (over, _) = compare(
        &measured(|_, t| pub_fields(t)),
        PUB_FIELDS,
        WIRE_FIELDS,
        CEILING,
        SLACK,
        "make the field private and give the type a method",
    );
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_public_field_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(|_, t| pub_fields(t)), PUB_FIELDS, WIRE_FIELDS, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn no_struct_gets_a_new_feature_field() {
    let (over, _) = compare(
        &measured(|_, t| feature_fields(t)),
        FEATURE_FIELDS,
        &[],
        CEILING,
        SLACK,
        "a feature's object has one field on `App` and no more; this figure only goes down, at the end of the restructuring",
    );
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_feature_field_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(|_, t| feature_fields(t)), FEATURE_FIELDS, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_field_typed_by_a_feature_is_counted_apart() {
    let text = "struct A {\n    pub a: u8,\n    pub(crate) b: Option<crate::features::x::Y>,\n    pub c: Vec<(u8, u8)>,\n    d: crate::features::z::Z,\n    pub(crate) e: crate::features::q::Q,\n}\n";
    assert_eq!((pub_fields(text), feature_fields(text)), (2, 2));
}

#[test]
fn a_feature_file_gets_no_new_bare_pub_item() {
    let (over, _) = compare(&measured(feature_pub), BARE_PUB, &[], CEILING, SLACK, "narrow it to `pub(super)` or `pub(crate)`");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_bare_pub_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(feature_pub), BARE_PUB, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_front_door_gets_no_new_bare_pub_item() {
    let (over, _) =
        compare(&measured(face_pub), FACE_PUB, &[], CEILING, SLACK, "re-export it from a submodule, or narrow it to `pub(crate)`");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_front_door_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(face_pub), FACE_PUB, &[], CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

/// The fakes that a lower crate offers the tests above it (`cfg(any(test, feature = "testing"))`) are
/// test items: their fields are not counted, and a plain `pub` struct next to them still is.
#[test]
fn a_test_helper_behind_the_testing_feature_is_not_counted_and_a_plain_struct_is() {
    let fake = "#[cfg(any(test, feature = \"testing\"))]\npub mod fake {\n    pub struct Fake {\n        pub socket: u8,\n        pub(crate) calls: u8,\n    }\n}\n";
    assert_eq!(pub_fields(fake), 0, "a fake's fields are test code");
    let plain = "pub struct Real {\n    pub field: u8,\n}\n";
    assert_eq!(pub_fields(&format!("{fake}{plain}")), 1, "the plain struct after it is still counted");
    assert_eq!(pub_fields(&format!("{plain}{fake}")), 1, "and before it");
    assert_eq!(
        pub_fields("#[cfg(feature = \"testing\")]\npub struct Gated {\n    pub a: u8,\n}\n"),
        1,
        "a feature gate alone is production code"
    );
}

#[test]
fn every_non_private_field_of_a_brace_struct_counts() {
    let text = "pub struct A {\n    pub a: u8,\n    pub(crate) b: u8,\n    c: Vec<std::collections::HashMap<u8, u8>>,\n    pub(in crate::x) e: u8,\n    pub d: Option<u8>,\n}\npub struct T(pub u8);\n// struct C { pub x: u8 }\nenum E { V { pub_like: u8 } }\n";
    assert_eq!(pub_fields(text), 4);
}

#[test]
fn a_nested_type_s_fields_are_not_the_struct_s() {
    assert_eq!(pub_fields("struct A {\n    f: fn(pub_x: u8) -> u8,\n    g: Box<dyn Fn(u8)>,\n}\n"), 0);
}

#[test]
fn a_bare_pub_item_is_counted_and_a_narrowed_one_is_not() {
    let text = "pub fn a() {}\npub(crate) fn b() {}\npub async fn c() {}\npub struct D;\npub use x::y;\npub mod m;\npub const E: u8 = 1;\n    pub unsafe fn f() {}\npub a: u8,\n// pub fn g() {}\n";
    assert_eq!(bare_pub(text), 5);
}
