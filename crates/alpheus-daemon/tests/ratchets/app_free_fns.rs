//! Free functions over `App`, file by file. A method turned into `fn f(app: &mut App, ..)` is still
//! `App`'s: it leaves the `APP_METHODS` count and takes the same place in the code. This ratchet
//! counts them so the first figure cannot be lowered by that rewrite alone; `APP_METHODS` plus
//! these is the honest measure of what still lives on `App`. See docs/ARCHITECTURE.md, "When code is
//! tidied".

use super::daemon_sources;

#[path = "app_free_fns_lists.rs"]
mod lists;
use lists::APP_FREE_FNS_BY_FILE;

/// Whether `sig` (a function's signature) takes `&App` or `&mut App`, whatever the path in front of
/// `App`.
fn takes_app(sig: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    sig.match_indices("App").any(|(at, _)| {
        let (before, after) = (&sig[..at], &sig[at + 3..]);
        if after.chars().next().is_some_and(ident) {
            return false;
        }
        let mut head = before;
        while let Some(rest) = head.strip_suffix("::") {
            head = rest.trim_end_matches(ident);
        }
        head.ends_with("&mut ") || head.ends_with('&')
    })
}

/// The free functions of `code` (a `fn` at the left margin, `pub` or not) that take `&App` or
/// `&mut App`; the signature is read up to its `{` or `;`.
pub fn app_free_fns(code: &str) -> usize {
    let mut count = 0;
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let item = super::without_visibility(line);
        let item = item.strip_prefix("const ").unwrap_or(item);
        let item = item.strip_prefix("async ").unwrap_or(item);
        let item = item.strip_prefix("unsafe ").unwrap_or(item);
        if line.starts_with(' ') || !item.starts_with("fn ") {
            continue;
        }
        let mut sig = line.to_string();
        while !sig.contains('{') && !sig.contains(';') {
            let Some(next) = lines.next() else { break };
            sig.push(' ');
            sig.push_str(next.trim());
        }
        let sig = sig.split(['{', ';']).next().unwrap_or("");
        if takes_app(sig) {
            count += 1;
        }
    }
    count
}

/// The files with such functions (daemon-relative path, count), sorted by path.
pub fn app_free_fns_by_file(files: &[(String, String)]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = files
        .iter()
        .map(|(path, text)| (path.clone(), app_free_fns(&super::production_code_without_comments(text))))
        .filter(|(_, n)| *n > 0)
        .collect();
    out.sort();
    out
}

/// What differs between the rows and the files, one sentence each; empty when they agree.
pub fn differences(found: &[(String, usize)], rows: &[(&str, usize)]) -> Vec<String> {
    const OVER: &str = "a method turned into a free function over App is still App's: put it on the feature's object";
    let mut out = Vec::new();
    for (path, n) in found {
        match rows.iter().find(|(p, _)| p == path) {
            None => out.push(format!("{path}: {n} free functions over App, not listed: {OVER}; if the file was moved, rename its row")),
            Some((_, row)) if n > row => out.push(format!("{path}: {n} free functions over App, over {row}: {OVER}")),
            Some((_, row)) if n < row => {
                out.push(format!("{path}: {n} free functions over App, under {row}: lower the row of {path} to {n}"));
            }
            Some(_) => {}
        }
    }
    for (path, row) in rows {
        if !found.iter().any(|(p, _)| p == path) {
            out.push(format!("{path}: listed at {row} but has no free function over App: remove the row, or rename it if the file moved"));
        }
    }
    out
}

#[test]
fn app_gets_no_new_free_function() {
    let found = app_free_fns_by_file(&daemon_sources(&super::daemon()));
    let said = differences(&found, APP_FREE_FNS_BY_FILE);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(APP_FREE_FNS_BY_FILE.windows(2).all(|w| w[0].0 < w[1].0), "APP_FREE_FNS_BY_FILE is sorted by path");
}

#[test]
fn a_free_function_over_app_is_counted_however_it_is_written() {
    let code = "fn a(app: &mut App) {}\n\
                pub(crate) fn b(x: u8, app: &App) -> u8 {\n    0\n}\n\
                pub fn c(\n    app: &mut crate::wayland::App,\n    n: u32,\n) {\n}\n\
                async fn d(app: &mut App);\n\
                fn e(app: &mut AppState) {}\n\
                fn f(app: App) {}\n\
                fn g(snapshot: &Snapshot) {}\n\
                impl App {\n    fn h(&mut self, other: &App) {}\n}\n\
                impl Other {\n    fn i(app: &mut App) {}\n}\n";
    assert_eq!(app_free_fns(code), 4, "a, b, c, d: not an impl's, not AppState, not App by value");
}

#[test]
fn the_rows_say_where_a_rise_or_a_fall_is() {
    let found = vec![("src/a.rs".to_string(), 3), ("src/b.rs".to_string(), 1)];
    let said = differences(&found, &[("src/a.rs", 2), ("src/b.rs", 2)]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("over 2") && said[0].contains("still App's"));
    assert!(said[1].contains("lower the row of src/b.rs to 1"));
}
