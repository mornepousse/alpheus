//! The shape a tidied crate keeps: the owner's rules of 2026-12-23, held for every crate of `TIDY`
//! and for no other. Constants come first in a file and its types before its first function, a file
//! holds one public type, a module that is one file and its tests is a file and not a folder, and
//! the files sit in folders named by role: a role folder's `mod.rs` is a list of modules, and so is
//! the `mod.rs` of its `tests/` folder, which holds the folder's tests. See docs/STYLE.md ("A tidied
//! crate").
//!
//! The readings are by line: an item is a line of a file's top level that starts at the margin, so
//! an item a macro writes, or one indented at the top level, is not seen.

use std::path::{Path, PathBuf};

use crate::source::{find_word, is_test_file, mask, members, production, read, root, rust_files};

/// The crates that have been tidied. The table only grows: one crate per tidying batch, added by
/// the batch that brings it to the three rules.
const TIDY: &[&str] = &[
    "alpheus-bar",
    "alpheus-card",
    "alpheus-quick",
    "alpheus-sources",
    "alpheus-compositor",
    "alpheus-config",
    "alpheus-displays",
    "alpheus-timer",
    "alpheus-notes",
    "alpheus-captures",
    "alpheus-shield",
    "alpheus-status",
    "alpheus-popups",
    "alpheus-settings",
    "alpheus-notify",
    "alpheus-sources-dbus",
    "alpheus-session-bus",
    "alpheus-launcher-kit",
    "alpheus-launcher",
    "alpheus-paint",
    "alpheus-surface",
    "alpheus-base",
    "alpheus-center",
    "alpheus-daemon",
    "alpheus-launch",
    "alpheus-wifi-qr",
    "alpheus-pinentry",
    "alpheus-polkit-prompt",
    "alpheus-keyring-prompt",
    "alpheus-polkit",
    "alpheus-lock",
    "alpheus",
    "alpheus-common",
    "alpheus-vocab",
];

/// The `.rs` files a tidied crate's `src/` may hold directly; the rest sit in a folder by role.
const ROOT_FILES: usize = 4;

/// What a line at the top level of a file starts.
#[derive(PartialEq)]
enum Item {
    Const(String),
    Logic,
    Other,
}

/// The first words of a top-level line, its visibility left out.
fn words(line: &str) -> Vec<&str> {
    let mut rest = line;
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    rest.split_whitespace().take(6).collect()
}

fn item_of(line: &str) -> Item {
    let words = words(line);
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

/// Whether a top-level line starts a free function: `fn` after its qualifiers (`const`, `async`,
/// `unsafe`, `extern` and its ABI).
fn starts_a_function(line: &str) -> bool {
    let words = words(line);
    let qualifier = |w: &&str| matches!(*w, "const" | "async" | "unsafe" | "extern") || w.starts_with('"');
    words.iter().find(|w| !qualifier(w)).is_some_and(|w| *w == "fn")
}

/// The type a top-level line declares, by name: a `struct`, an `enum`, a `union`, a `trait` or a
/// `type` alias.
fn type_of(line: &str) -> Option<String> {
    let words = words(line);
    let at = usize::from(words.first() == Some(&"unsafe"));
    if !matches!(*words.get(at)?, "struct" | "enum" | "union" | "trait" | "type") {
        return None;
    }
    let name: String = words.get(at + 1)?.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    (!name.is_empty()).then_some(name)
}

/// The top-level lines of a production source that start at the margin, each with its line number
/// from 1. Test-configured items are not read; neither is the inside of any block.
fn top_level(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    for (i, line) in production(src).code.lines().enumerate() {
        if depth == 0 && !line.trim().is_empty() && !line.starts_with(char::is_whitespace) {
            out.push((i + 1, line.to_string()));
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    out
}

/// The module-level types of a production source that come after its first module-level free
/// `fn`, as (name, line). An `impl` is not a function here: a type, its `impl`, then a second type
/// is the shape "types at the top".
fn late_types(src: &str) -> Vec<(String, usize)> {
    let mut late = Vec::new();
    let mut seen_fn = false;
    for (line, text) in top_level(src) {
        if starts_a_function(&text) {
            seen_fn = true;
        } else if let Some(name) = type_of(&text).filter(|_| seen_fn) {
            late.push((name, line));
        }
    }
    late
}

/// The module-level types a production source declares `pub`, by name. A restricted visibility
/// (`pub(crate)`, `pub(super)`, `pub(in ..)`) is not public here, nor is a private type: a helper
/// that serves its file may stay in it.
fn public_types(src: &str) -> Vec<String> {
    top_level(src).iter().filter(|(_, text)| text.starts_with("pub ")).filter_map(|(_, text)| type_of(text)).collect()
}

/// What a module file holds besides its doc, its attributes and its `mod` and `use` lines, as (the
/// line's first words, line): a list of modules holds none. A module written inline is not a line
/// of the list.
fn beyond_a_list(src: &str) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (line, text) in top_level(src) {
        let words = words(&text);
        let listed = match words.first().copied().unwrap_or("") {
            "mod" => text.trim_end().ends_with(';'),
            "use" => true,
            w => w.starts_with('#') || w.starts_with('}') || w.starts_with(']') || w.starts_with(')'),
        };
        if !listed {
            found.push((words.iter().take(2).copied().collect::<Vec<_>>().join(" "), line));
        }
    }
    found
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
pub fn tidied(root: &Path) -> Vec<(String, PathBuf)> {
    let all = members(root);
    TIDY.iter()
        .map(|name| {
            let (_, dir) = all.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} of TIDY is not a workspace member"));
            (name.to_string(), dir.join("src"))
        })
        .collect()
}

pub fn rel(root: &Path, path: &Path) -> String {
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
fn types_come_before_functions() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for file in rust_files(&src).iter().filter(|f| !is_test_file(&rel(&src, f))) {
            seen += 1;
            for (name, line) in late_types(&read(file)) {
                faults.push(format!(
                    "{}:{line}: `{name}` comes after the first `fn`: in a tidied crate a file's types are above its functions; cut the file, or move the helper type to the top",
                    rel(&root, file)
                ));
            }
        }
    }
    assert!(seen >= 30, "the production files were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_file_holds_one_public_type() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for file in rust_files(&src).iter().filter(|f| !is_test_file(&rel(&src, f))) {
            seen += 1;
            let types = public_types(&read(file));
            if types.len() > 1 {
                faults.push(format!(
                    "{} declares {} public types ({}): in a tidied crate a file holds one; give each public type its own file, named after it",
                    rel(&root, file),
                    types.len(),
                    types.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ")
                ));
            }
        }
    }
    assert!(seen >= 30, "the production files were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_role_folder_s_module_file_is_a_list() {
    let root = root();
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (_, src) in tidied(&root) {
        for (name, _) in entries(&src).into_iter().filter(|(name, dir)| *dir && src.join(name).join("mod.rs").is_file()) {
            seen += 1;
            let file = src.join(name).join("mod.rs");
            for (item, line) in beyond_a_list(&read(&file)) {
                faults.push(format!(
                    "{}:{line}: `{item}`: in a tidied crate a role folder's `mod.rs` is its doc and its `mod` and `use` lines; move this to a file named for what it holds",
                    rel(&root, &file)
                ));
            }
        }
    }
    assert!(seen >= 6, "the role folders' module files were read: {seen}");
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
fn the_types_reading_bites() {
    let late = |src: &str| late_types(src);
    let named = |names: &[(&str, usize)]| -> Vec<(String, usize)> { names.iter().map(|(n, l)| (n.to_string(), *l)).collect() };
    assert_eq!(late("fn f() {}\n\n/// Doc.\n#[derive(Debug)]\npub(crate) struct S {\n    a: u8,\n}\n"), named(&[("S", 5)]));
    assert_eq!(
        late("pub const unsafe fn f() {}\nenum E {}\npub trait T {}\ntype A<'a> = &'a u8;\nunion U {\n    a: u8,\n}\npub struct P(u8);\n"),
        named(&[("E", 2), ("T", 3), ("A", 4), ("U", 5), ("P", 8)])
    );
    assert_eq!(late("pub(in crate::a) async fn f() {}\nunsafe trait T {}\n"), named(&[("T", 2)]), "qualifiers");
    assert_eq!(late("extern \"C\" fn f() {}\nstruct S;\n"), named(&[("S", 2)]), "an ABI");
    assert!(
        late("struct A;\nimpl A {\n    fn new() -> A {\n        A\n    }\n}\nstruct B<T>(T);\nimpl<T> B<T> {}\nfn f() {}\n").is_empty(),
        "an impl is no function"
    );
    assert!(
        late("const A: u8 = 1;\nenum E {}\ntrait T {\n    fn f(&self);\n}\nfn g() {\n    struct Local;\n}\n").is_empty(),
        "inside a block"
    );
    assert!(late("fn f() {}\n#[cfg(test)]\nstruct Fake;\n#[cfg(test)]\nmod tests {\n    struct T;\n}\n").is_empty(), "test code");
    assert!(
        late("fn f() {\n    let s = \"\nstruct X;\n\";\n}\n// struct Y;\nfn types() {}\nfn structure() {}\n").is_empty(),
        "a string, a comment, a name"
    );
    assert!(late("fn f() {}\nconst A: u8 = 1;\nuse a::b;\nmod m;\n").is_empty(), "no type at all");
}

#[test]
fn the_public_types_reading_bites() {
    assert_eq!(public_types("/// Doc.\n#[derive(Debug)]\npub enum A {\n    X,\n}\n\npub struct B(u8);\nimpl B {}\n"), ["A", "B"]);
    assert_eq!(
        public_types("pub type A<'a> = &'a u8;\npub trait T {\n    fn f(&self);\n}\npub unsafe trait U {}\npub union V {\n    a: u8,\n}\n"),
        ["A", "T", "U", "V"]
    );
    assert_eq!(
        public_types("pub struct Kept;\npub(crate) struct C;\npub(super) enum S {}\npub(in crate::paint) type P = u8;\nstruct Private;\n"),
        ["Kept"],
        "a restricted or private helper"
    );
    assert_eq!(
        public_types("pub struct A;\nimpl A {\n    pub const N: u8 = 1;\n}\npub fn f() {\n    pub struct Local;\n}\n"),
        ["A"],
        "inside a block"
    );
    assert_eq!(
        public_types("pub struct A;\n#[cfg(test)]\npub struct Fake;\n#[cfg(test)]\nmod tests {\n    pub struct T;\n}\n"),
        ["A"],
        "test code"
    );
    assert_eq!(
        public_types("pub struct A;\n// pub struct Gone;\npub fn types() {\n    let s = \"\npub enum X {}\n\";\n}\n"),
        ["A"],
        "a comment, a string"
    );
    assert!(
        public_types("pub fn f() {}\npub const A: u8 = 1;\npub mod m;\npub use a::B;\npub static S: u8 = 2;\n").is_empty(),
        "no type at all"
    );
}

#[test]
fn the_role_list_reading_bites() {
    let words = |src: &str| -> Vec<String> { beyond_a_list(src).into_iter().map(|(w, _)| w).collect() };
    let list = "//! The role.\n//!\n//! More.\n\npub mod a;\npub(crate) mod b;\n#[cfg(any(test, feature = \"testing\"))]\npub mod testing;\n\nuse a::{\n    X,\n    Y,\n};\npub use b::Z;\n\n#[cfg(test)]\nmod tests;\n";
    assert!(beyond_a_list(list).is_empty());
    assert_eq!(beyond_a_list(&format!("{list}pub fn f() {{}}\n")), [("fn f()".to_string(), 18)]);
    assert_eq!(
        words("mod a;\nstruct S;\nimpl S {\n    fn f() {}\n}\npub(super) enum E {}\ntrait T {}\nconst A: u8 = 1;\npub static B: u8 = 2;\n"),
        ["struct S;", "impl S", "enum E", "trait T", "const A:", "static B:"]
    );
    assert_eq!(
        words("mod a;\nconst fn f() {}\ntype A = u8;\nmacro_rules! m {\n    () => {};\n}\n"),
        ["const fn", "type A", "macro_rules! m"]
    );
    assert_eq!(words("mod a;\nmod inline {\n    pub fn f() {}\n}\n"), ["mod inline"], "a module written inline");
    assert!(
        beyond_a_list("mod a;\n// fn gone() {}\n#[cfg(test)]\nfn fake() {}\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n").is_empty(),
        "a comment, test code"
    );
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
