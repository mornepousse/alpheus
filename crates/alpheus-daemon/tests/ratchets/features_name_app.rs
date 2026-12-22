//! I1a: a feature never names `App`, except in its Wayland glue. The glue is a `Dispatch` impl or a
//! `QueueHandle<App>` parameter (and the `use` lines of a file that has one), in a listed file. Any
//! other occurrence in a feature of `App` or the `wayland` module is counted (each occurrence, not
//! each line), file by file, and only goes down, target 0. See docs/ARCHITECTURE.md, "Invariants".

use super::{feature_of, production_code_without_comments, production_files};

#[path = "features_name_app_lists.rs"]
mod lists;
pub use lists::{APP_NAMED_BY_FILE, GLUE_FILES};

const DAEMON: &str = "crates/alpheus-daemon/";

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// How many times `line` holds `word` as a whole identifier.
fn count_word(line: &str, word: &str) -> usize {
    line.match_indices(word)
        .filter(|(at, _)| {
            !line[..*at].chars().next_back().is_some_and(is_ident) && !line[at + word.len()..].chars().next().is_some_and(is_ident)
        })
        .count()
}

/// What a file's production code does with `App`: `(glue, other)` occurrences of `App` or
/// `wayland`, each one counted, so a second `App` on a line, or a method added to an existing
/// `impl App {`, is not hidden by the line it joins. A glue occurrence is on a line holding
/// `QueueHandle<` or `Dispatch<`; the `use` lines of a file that has a glue line are glue too.
pub fn naming(text: &str) -> (usize, usize) {
    let code = production_code_without_comments(text);
    let glue = |l: &str| l.contains("QueueHandle<") || l.contains("Dispatch<");
    let has_glue = code.lines().any(|l| count_word(l, "App") + count_word(l, "wayland") > 0 && glue(l));
    let (mut in_glue, mut other) = (0, 0);
    // Inside `impl App {` and `impl X for App {` (closed by a `}` in column 0), `Self` is `App`.
    let mut in_app_impl = false;
    for line in code.lines() {
        if line.starts_with("impl") {
            in_app_impl = count_word(line, "App") > 0;
        } else if line.starts_with('}') {
            in_app_impl = false;
        }
        let me = if in_app_impl { count_word(line, "Self") } else { 0 };
        let n = count_word(line, "App") + count_word(line, "wayland");
        if glue(line) || (has_glue && line.trim_start().starts_with("use ")) {
            in_glue += n;
        } else {
            other += n + me;
        }
    }
    (in_glue, other)
}

/// The features' files with their glue lines and their other lines naming `App` (daemon-relative
/// path, glue, other), sorted by path, files that name none left out.
pub fn found(files: &[(String, String)]) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    for (rel, text) in files {
        if feature_of(rel).is_none() {
            continue;
        }
        let (glue, other) = naming(text);
        if glue + other > 0 {
            out.push((rel.strip_prefix(DAEMON).unwrap_or(rel).to_string(), glue, other));
        }
    }
    out.sort();
    out
}

/// What differs between the lists and the code; empty when they agree.
pub fn differences(found: &[(String, usize, usize)], rows: &[(&str, usize)], glue_files: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, glue, other) in found {
        if *glue > 0 && !glue_files.contains(&path.as_str()) {
            out.push(format!(
                "{path}: names App in Wayland glue and is not a glue file: a feature never names App (ARCHITECTURE.md, I1a); \
                 hand the glue to `wayland/` or a state the root passes in"
            ));
        }
        match rows.iter().find(|(p, _)| p == path) {
            None if *other > 0 => out.push(format!(
                "{path}: {other} occurrences of App or wayland outside the glue, not listed: take what it needs as arguments (I1a), not `&mut App`"
            )),
            Some((_, row)) if other > row => {
                out.push(format!("{path}: {other} occurrences of App or wayland, over {row}: take what it needs as arguments (I1a)"));
            }
            Some((_, row)) if other < row => {
                out.push(format!("{path}: {other} occurrences of App or wayland, under {row}: lower the row of {path} to {other}"));
            }
            _ => {}
        }
    }
    for (path, row) in rows {
        if !found.iter().any(|(p, _, o)| p == path && *o > 0) {
            out.push(format!("{path}: listed at {row} but names App only in glue or not at all: remove the row"));
        }
    }
    for path in glue_files {
        if !found.iter().any(|(p, g, _)| p == path && *g > 0) {
            out.push(format!("{path}: listed as glue but has no glue line: remove it from GLUE_FILES"));
        }
    }
    out
}

#[test]
fn features_name_app_only_in_glue() {
    let files = production_files(Some("alpheus-daemon"));
    let said = differences(&found(&files), APP_NAMED_BY_FILE, GLUE_FILES);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(APP_NAMED_BY_FILE.windows(2).all(|w| w[0].0 < w[1].0), "APP_NAMED_BY_FILE is sorted by path");
    assert!(GLUE_FILES.windows(2).all(|w| w[0] < w[1]), "GLUE_FILES is sorted by path");
}

#[test]
fn a_dispatch_impl_and_a_queue_handle_are_glue_and_other_names_are_not() {
    let text = "use crate::wayland::App;\nimpl Dispatch<X, ()> for App {\n}\nfn bind(qh: &QueueHandle<App>) {}\nfn f(app: &mut App) {}\nstruct QuickApp;\n";
    assert_eq!(naming(text), (4, 1));
    assert_eq!(naming("use crate::wayland::App;\nfn f(app: &mut App) {}\n"), (0, 3));
}

#[test]
fn self_in_an_app_impl_names_app() {
    assert_eq!(naming("impl App {\n    fn f(&self) { Self::g(); }\n}\nimpl Other {\n    fn f() { Self::g(); }\n}\n"), (0, 2));
    assert_eq!(naming("impl Dispatch<X, ()> for App {\n    fn f(qh: &QueueHandle<Self>) {}\n    fn g() { Self::h() }\n}\n"), (1, 1));
}

#[test]
fn every_occurrence_counts_not_only_every_line() {
    assert_eq!(naming("fn f(a: &mut App, b: &App) -> Option<App> {}\n"), (0, 3));
    assert_eq!(naming("fn f(a: &mut App) {}\nfn g(a: &mut App) {}\n"), (0, 2));
}

#[test]
fn a_comment_a_test_and_a_longer_name_do_not_name_app() {
    let text = "// the App\nstruct AppState;\nstruct Wayland;\n#[cfg(test)]\nmod tests {\n    fn f(app: &mut App) {}\n}\n";
    assert_eq!(naming(text), (0, 0));
}

#[test]
fn a_new_offender_a_stale_row_and_a_new_glue_file_all_fail() {
    let f = |p: &str, g, o| (p.to_string(), g, o);
    let said = differences(&[f("a", 0, 2), f("b", 1, 0), f("c", 0, 1)], &[("a", 1), ("d", 3)], &["e"]);
    assert_eq!(said.len(), 5, "{said:?}");
    assert!(said[0].contains("a: 2 occurrences") && said[0].contains("over 1"));
    assert!(said[1].contains("b:") && said[1].contains("not a glue file"));
    assert!(said[2].contains("c: 1 occurrences") && said[2].contains("not listed"));
    assert!(said[3].contains("d:") && said[3].contains("remove the row"));
    assert!(said[4].contains("e:") && said[4].contains("GLUE_FILES"));
    assert!(differences(&[f("a", 0, 1)], &[("a", 1)], &[]).is_empty());
}
