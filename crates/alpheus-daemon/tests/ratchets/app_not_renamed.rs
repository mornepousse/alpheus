//! `App` is never renamed. The I1a and I1b ratchets and the per-file method count find `App` by
//! its name, so `use crate::wayland::App as Root;` or `type Root = App;` would hide a file from all
//! of them. No alias exists today and none may be added: the count is not a ratchet, it is a wall.
//! See docs/ARCHITECTURE.md, "Invariants".

use super::production_code_without_comments;

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The byte offsets where `line` holds `App` as a whole identifier.
fn app_words(line: &str) -> Vec<usize> {
    line.match_indices("App")
        .map(|(at, _)| at)
        .filter(|at| !line[..*at].chars().next_back().is_some_and(is_ident) && !line[at + 3..].chars().next().is_some_and(is_ident))
        .collect()
}

/// The lines (1-based, text) of `text`'s production code that rename `App`: `App as <name>`,
/// `<name> as App`, or a `type` alias whose right side names `App`.
pub fn renames(text: &str) -> Vec<(usize, String)> {
    let code = production_code_without_comments(text);
    let mut out = Vec::new();
    for (n, line) in code.lines().enumerate() {
        let words = app_words(line);
        if words.is_empty() {
            continue;
        }
        let as_after = words.iter().any(|at| line[at + 3..].trim_start().starts_with("as ") && line[at + 3..].starts_with(' '));
        let as_before = words.iter().any(|at| line[..*at].trim_end().ends_with(" as") && line[..*at].ends_with(' '));
        let head = line.trim_start();
        let head = head.strip_prefix("pub").map_or(head, |r| r.trim_start_matches(|c| c != ' ').trim_start());
        let alias = head.starts_with("type ") && line.split_once('=').is_some_and(|(_, rhs)| !app_words(rhs).is_empty());
        if as_after || as_before || alias {
            out.push((n + 1, line.trim().to_string()));
        }
    }
    out
}

#[test]
fn app_is_never_renamed() {
    let mut said = Vec::new();
    for (rel, text) in super::production_files(Some("alpheus-daemon")) {
        for (n, line) in renames(&text) {
            said.push(format!(
                "{rel}:{n}: `{line}` renames App: the ratchets find App by name (I1a, I1b, methods by file); use `App` as it is"
            ));
        }
    }
    assert!(said.is_empty(), "\n{}", said.join("\n"));
}

#[test]
fn an_alias_of_app_is_found_and_a_longer_name_is_not() {
    let hits = |t: &str| renames(t).len();
    assert_eq!(hits("use crate::wayland::App as Root;\n"), 1);
    assert_eq!(hits("use crate::wayland::{\n    App as Root,\n};\n"), 1);
    assert_eq!(hits("use other::Thing as App;\n"), 1);
    assert_eq!(hits("type Root = App;\npub(crate) type R2 = crate::wayland::App;\n"), 2);
    assert_eq!(hits("type Handle = Rc<RefCell<App>>;\n"), 1);
    assert_eq!(hits("use crate::wayland::App;\ntype Q = QuickApp;\nuse x::AppState as S;\n// type R = App;\n"), 0);
}
