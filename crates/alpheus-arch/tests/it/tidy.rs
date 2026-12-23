//! The shape a tidied crate keeps: the owner's three rules of 2026-12-23, held for every crate of
//! `TIDY` and for no other. Constants come first in a file, a module that is one file and its tests
//! is a file and not a folder, and the files sit in folders named by role, with the tests of a
//! folder in its `tests/` folder whose `mod.rs` is a list of modules. See docs/STYLE.md ("A tidied
//! crate").

use std::path::{Path, PathBuf};

use crate::source::{find_word, is_test_file, mask, members, production, read, root, rust_files};

/// The crates that have been tidied. The table only grows: one crate per tidying batch, added by
/// the batch that brings it to the three rules.
const TIDY: &[&str] = &["alpheus-bar"];

/// The `.rs` files a tidied crate's `src/` may hold directly; the rest sit in a folder by role.
const ROOT_FILES: usize = 4;

/// What a line at the top level of a file starts.
#[derive(PartialEq)]
enum Item {
    Const(String),
    Logic,
    Other,
}

fn item_of(line: &str) -> Item {
    let mut rest = line;
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    let words: Vec<&str> = rest.split_whitespace().take(3).collect();
    let word = |i: usize| words.get(i).copied().unwrap_or("");
    let starts_fn = |w: &str| matches!(w, "fn" | "async" | "unsafe" | "extern");
    match word(0) {
        "const" if starts_fn(word(1)) => Item::Logic,
        "const" | "static" => {
            let name = if word(1) == "mut" { word(2) } else { word(1) };
            match name.trim_end_matches(':') {
                // `const _: () = assert!(..)` checks the type it follows.
                "_" => Item::Other,
                name => Item::Const(name.to_string()),
            }
        }
        "impl" => Item::Logic,
        w if starts_fn(w) || w.starts_with("impl<") => Item::Logic,
        _ => Item::Other,
    }
}

/// The module-level constants and statics of a production source that come after its first
/// module-level `fn` or `impl`, by name. Test-configured items are not read; neither is the inside
/// of any block (an `impl`'s associated constants, a function's own, an inline module's).
fn late_constants(src: &str) -> Vec<String> {
    let mut late = Vec::new();
    let (mut depth, mut seen_logic) = (0i32, false);
    for line in production(src).code.lines() {
        if depth == 0 && !line.starts_with(char::is_whitespace) {
            match item_of(line) {
                Item::Logic => seen_logic = true,
                Item::Const(name) if seen_logic => late.push(name),
                _ => {}
            }
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    late
}

/// Whether a folder's entries (name, is a folder) are one `mod.rs` and nothing but its tests:
/// `tests.rs`, a `tests/` folder, or neither. A `snapshots` folder is not content.
fn is_a_module_and_its_tests(entries: &[(String, bool)]) -> bool {
    let is_tests = |(name, dir): &(String, bool)| if *dir { name == "tests" || name == "snapshots" } else { name == "tests.rs" };
    entries.iter().any(|(name, dir)| !dir && name == "mod.rs") && entries.iter().all(|e| (!e.1 && e.0 == "mod.rs") || is_tests(e))
}

fn entries(dir: &Path) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().is_dir()))
        .collect();
    out.sort();
    out
}

/// Every folder under `dir`, `dir` left out, sorted; a `tests` or `snapshots` folder is not entered.
fn module_folders(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for (name, is_dir) in entries(&d) {
            if is_dir && name != "tests" && name != "snapshots" {
                out.push(d.join(&name));
                stack.push(d.join(name));
            }
        }
    }
    out.sort();
    out
}

/// Whether a source holds a function: what a `tests/mod.rs` must not.
fn holds_a_function(src: &str) -> bool {
    find_word(&mask(src).code, "fn").is_some()
}

/// The tidied crates as (name, `src` folder); a name of `TIDY` that is no member fails.
fn tidied(root: &Path) -> Vec<(String, PathBuf)> {
    let all = members(root);
    TIDY.iter()
        .map(|name| {
            let (_, dir) = all.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} of TIDY is not a workspace member"));
            (name.to_string(), dir.join("src"))
        })
        .collect()
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")
}

#[test]
fn constants_come_first() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for file in rust_files(&src).iter().filter(|f| !is_test_file(&rel(&src, f))) {
            seen += 1;
            let late = late_constants(&read(file));
            if !late.is_empty() {
                faults.push(format!(
                    "{}: {} must come before the first `fn` or `impl`: in a tidied crate a file's constants and statics are at its top",
                    rel(&root, file),
                    late.join(", ")
                ));
            }
        }
    }
    assert!(seen >= 30, "the production files were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn no_folder_holds_only_a_module_and_its_tests() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for folder in module_folders(&src) {
            seen += 1;
            if is_a_module_and_its_tests(&entries(&folder)) {
                faults.push(format!(
                    "{} holds only `mod.rs` and its tests: in a tidied crate such a module is a file of its role's folder, its tests a file of that folder's `tests/`",
                    rel(&root, &folder)
                ));
            }
        }
    }
    assert!(seen >= 7, "the folders were walked: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_source_root_is_a_short_list() {
    let root = root();
    for (name, src) in tidied(&root) {
        let files: Vec<String> = entries(&src).into_iter().filter(|(n, dir)| !dir && n.ends_with(".rs")).map(|(n, _)| n).collect();
        assert!(files.iter().any(|f| f == "lib.rs" || f == "main.rs"), "{name}: the crate's root was found in {}", rel(&root, &src));
        assert!(
            files.len() <= ROOT_FILES,
            "{} holds {} `.rs` files directly ({}): a tidied crate keeps at most {ROOT_FILES} there, the others in a folder named by role",
            rel(&root, &src),
            files.len(),
            files.join(", ")
        );
    }
}

#[test]
fn no_tests_module_list_holds_a_test() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for file in rust_files(&src).iter().filter(|f| rel(&src, f).ends_with("tests/mod.rs")) {
            seen += 1;
            if holds_a_function(&read(file)) {
                faults.push(format!(
                    "{} holds a function: in a tidied crate a `tests/mod.rs` is a list of modules, each test in the file named for what it tests",
                    rel(&root, file)
                ));
            }
        }
    }
    assert!(seen >= 6, "the module lists were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_constants_reading_bites() {
    assert_eq!(late_constants("fn f() {}\n/// Doc.\npub(crate) const A: u8 = 1;\nstatic mut B: u8 = 2;\n"), ["A", "B"]);
    assert_eq!(late_constants("struct S;\nimpl<T> S {\n    const IN: u8 = 1;\n}\npub static C: u8 = 3;\n"), ["C"], "after an impl");
    assert!(late_constants("use a::b;\nconst A: u8 = 1;\nstatic B: [u8; 2] = [\n    1,\n    2,\n];\nstruct S;\nfn f() {}\n").is_empty());
    assert!(
        late_constants("const fn f() {}\npub const unsafe fn g() {}\nfn h() {\n    const LOCAL: u8 = 1;\n}\n").is_empty(),
        "no constant at all"
    );
    assert_eq!(late_constants("const fn f() {}\nconst A: u8 = 1;\n"), ["A"], "a const fn is a function");
    assert!(
        late_constants("fn f() {}\nimpl S {\n    const IN: u8 = 1;\n}\nmod inner {\n    const DEEP: u8 = 1;\n}\n").is_empty(),
        "inside a block"
    );
    assert!(
        late_constants("fn f() {}\n#[cfg(test)]\nmod tests {\n    const T: u8 = 1;\n}\n#[cfg(test)]\nconst U: u8 = 1;\n").is_empty(),
        "test code"
    );
    assert!(late_constants("fn f() {\n    let s = \"\nconst X: u8 = 1;\n\";\n}\n// const Y: u8 = 1;\n").is_empty(), "a string, a comment");
    assert!(late_constants("struct S;\nimpl S {}\nconst _: () = assert!(true);\n").is_empty(), "an assertion on the type above");
}

#[test]
fn the_folder_reading_bites() {
    let folder =
        |names: &[&str]| -> Vec<(String, bool)> { names.iter().map(|n| (n.trim_end_matches('/').to_string(), n.ends_with('/'))).collect() };
    assert!(is_a_module_and_its_tests(&folder(&["mod.rs", "tests.rs"])));
    assert!(is_a_module_and_its_tests(&folder(&["mod.rs", "tests/"])));
    assert!(is_a_module_and_its_tests(&folder(&["mod.rs", "snapshots/", "tests.rs", "tests/"])), "snapshots are not content");
    assert!(is_a_module_and_its_tests(&folder(&["mod.rs"])), "a module alone is a file too");
    assert!(!is_a_module_and_its_tests(&folder(&["mod.rs", "run.rs", "tests/"])), "a second file");
    assert!(!is_a_module_and_its_tests(&folder(&["mod.rs", "styles/", "tests/"])), "a folder below");
    assert!(!is_a_module_and_its_tests(&folder(&["list.rs", "tests/"])), "no mod.rs: not a module's folder");
    assert!(!is_a_module_and_its_tests(&folder(&["mod.rs", "tests"])), "a file named tests is content");
}

#[test]
fn the_module_list_reading_bites() {
    assert!(holds_a_function("mod actions;\n\n#[test]\nfn a_test() {}\n"));
    assert!(holds_a_function("mod actions;\npub(super) fn helper() -> u8 { 1 }\n"));
    assert!(!holds_a_function("//! The tests of fn-shaped things.\nmod actions;\npub(crate) mod support;\n// fn gone() {}\n"));
}

#[test]
fn every_tidied_crate_is_a_member_named_once() {
    let root = root();
    assert_eq!(tidied(&root).len(), TIDY.len());
    let mut names = TIDY.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), TIDY.len(), "a crate is listed once");
}
