//! Ratchets: what is not tidied yet cannot get worse. Each figure is today's count and only goes
//! down; a count that differs from its constant fails, higher or lower. See docs/ARCHITECTURE.md,
//! "When code is tidied".

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::production_code_without_comments;
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// Fields of `App` that are not a feature's object.
const APP_FIELDS: usize = 75;
/// Methods in the `impl App` blocks.
const APP_METHODS: usize = 532;
/// `.rs` files at the root of the daemon's `src/`.
const ROOT_FILES: usize = 39;

fn daemon() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// A line without its leading `pub` or `pub(...)`.
fn without_visibility(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("pub") else { return line };
    let rest = if rest.starts_with('(') { rest.split_once(')').map_or(rest, |(_, t)| t) } else { rest };
    rest.trim_start()
}

/// The fields of `pub struct App {`: a line at four spaces, `[visibility] name: type`, whose type
/// is not a `crate::features::` one.
fn app_fields(code: &str) -> usize {
    let mut lines = code.lines().skip_while(|l| *l != "pub struct App {");
    lines.next();
    lines
        .take_while(|l| *l != "}")
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .map(without_visibility)
        .filter(|l| {
            l.split_once(':').is_some_and(|(name, ty)| {
                !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !ty.contains("crate::features::")
            })
        })
        .count()
}

/// The methods of the `impl App {` and `impl <path>::App {` blocks: a `fn` at four spaces.
fn app_methods(code: &str) -> usize {
    let mut inside = false;
    let mut count = 0;
    for line in code.lines() {
        if !line.starts_with(' ') && !line.is_empty() {
            let head = line.strip_prefix("impl ").and_then(|r| r.strip_suffix(" {"));
            inside = head.is_some_and(|h| h == "App" || h.ends_with("::App"));
        } else if inside && line.starts_with("    ") && !line.starts_with("     ") {
            let item = line.trim_start();
            let item = without_visibility(item);
            let item = item.strip_prefix("const ").unwrap_or(item);
            let item = item.strip_prefix("async ").unwrap_or(item);
            let item = item.strip_prefix("unsafe ").unwrap_or(item);
            if item.starts_with("fn ") {
                count += 1;
            }
        }
    }
    count
}

fn check(name: &str, found: usize, constant: usize, what: &str) {
    assert!(found <= constant, "{name}: {found} found, over {constant}: {what}");
    assert!(found >= constant, "{name}: {found} found, under {constant}: lower the constant to {found}");
}

#[test]
fn app_gets_no_new_field() {
    let text = std::fs::read_to_string(daemon().join("src/wayland.rs")).unwrap();
    check("App's fields", app_fields(&production_code_without_comments(&text)), APP_FIELDS, "put it on the feature's object");
}

#[test]
fn app_gets_no_new_method() {
    let methods: usize = files_under(&daemon().join("src")).iter().map(|(_, t)| app_methods(&production_code_without_comments(t))).sum();
    check("App's methods", methods, APP_METHODS, "put it on the object it is about, or free one first");
}

#[test]
fn the_daemon_s_root_gets_no_new_file() {
    let root =
        std::fs::read_dir(daemon().join("src")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")).count();
    check("the daemon's root files", root, ROOT_FILES, "put the file in a feature's folder");
}

#[test]
fn a_feature_s_object_is_not_counted() {
    let code = "pub struct App {\n    pub(crate) a: u8,\n    pub(crate) battery: crate::features::battery::BatteryApp,\n    b: Option<u8>,\n}\nstruct Other {\n    c: u8,\n}\n";
    assert_eq!(app_fields(code), 2);
}

#[test]
fn only_app_s_own_methods_are_counted() {
    let code = "impl App {\n    pub(crate) fn a(&self) {\n        fn inner() {}\n    }\n    async fn b() {}\n}\nimpl crate::wayland::App {\n    fn c() {}\n}\nimpl Drop for App {\n    fn drop(&mut self) {}\n}\nimpl Apple {\n    fn d() {}\n}\n";
    assert_eq!(app_methods(code), 3);
}
