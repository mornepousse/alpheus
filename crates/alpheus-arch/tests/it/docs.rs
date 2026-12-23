//! The living documents name only what exists. A path in backticks is a file or a folder of the
//! repository, a `alpheus_x::` path names a crate and one of its modules, and a test that a
//! document cites is a function (the rule is on `cited`). Living: `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, the
//! Unreleased section of `CHANGELOG.md`, `docs/*.md`, `docs/features/*.md` and each crate's
//! `AGENTS.md` and `MAP.md`. The specs, plans and notes and the released sections describe the past and are not
//! read.
//!
//! What is a path: a span of path characters, a `:line` suffix dropped, that starts with `crates/`
//! or a crate's folder name (a crate's name stands for its folder or its `src/`); or starts
//! with `src/`, `tests/` or `docs/` and has an extension or a trailing slash; or holds a slash and
//! ends in `.rs` or in a slash. A rooted path must exist; a relative one must be the end of a path
//! that does. A span with a placeholder (`<name>`, `*`, a space) is no path. A bare file name is
//! not checked: `mod.rs` says nothing alone. Fenced blocks are not read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::source::{find_word, read, root, rust_files};

/// The most lines a crate's `AGENTS.md` may have: it is read before every change to the crate.
const CRATE_PAGE_LINES: usize = 25;

/// What the checks look names up in: every file and folder as a path from the root, every ending
/// of those paths, the crates' folders and the modules their roots name, every function's name.
#[derive(Default)]
pub struct Tree {
    paths: BTreeSet<String>,
    endings: BTreeSet<String>,
    crates: BTreeSet<String>,
    functions: BTreeSet<String>,
    /// Each function's files, as paths from the root.
    places: BTreeMap<String, BTreeSet<String>>,
}

impl Tree {
    /// A tree of these paths (a folder ends in `/`), for the canary.
    pub fn of(paths: &[&str], functions: &[&str]) -> Tree {
        let mut tree = Tree::default();
        for path in paths {
            tree.add(path);
        }
        tree.functions = functions.iter().map(|f| f.to_string()).collect();
        tree
    }

    /// The tree with the function `name` in the file `path`.
    pub fn with(mut self, path: &str, name: &str) -> Tree {
        self.add(path);
        self.define(path, name);
        self
    }

    fn define(&mut self, path: &str, name: &str) {
        self.functions.insert(name.to_string());
        self.places.entry(name.to_string()).or_default().insert(path.to_string());
    }

    /// `name` is a function of a file that `path` names: the file itself by an ending of its path,
    /// or a file of the folder that carries its stem (`tests/memory.rs` and `tests/memory/x.rs`).
    fn defined_in(&self, name: &str, path: &str) -> bool {
        let path = without_line(path).trim_end_matches('/');
        let folder = format!("{}/", path.strip_suffix(".rs").unwrap_or(path));
        let ends =
            |file: &str, end: &str| file.ends_with(end) && (file.len() == end.len() || file[..file.len() - end.len()].ends_with('/'));
        self.places
            .get(name)
            .is_some_and(|files| files.iter().any(|f| ends(f, path) || f.starts_with(&folder) || f.contains(&format!("/{folder}"))))
    }

    /// `name` is a function of a file with `module` in its path, as a folder or as the file's stem.
    fn defined_under(&self, name: &str, module: &str) -> bool {
        self.places.get(name).is_some_and(|files| files.iter().any(|f| f.trim_end_matches(".rs").split('/').any(|part| part == module)))
    }

    fn add(&mut self, path: &str) {
        let path = path.trim_end_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        for end in 1..=parts.len() {
            self.paths.insert(parts[..end].join("/"));
            self.endings.extend((0..end).map(|start| parts[start..end].join("/")));
        }
        if let ["crates", name, ..] = parts[..] {
            self.crates.insert(name.to_string());
        }
    }

    /// `seg` is a module of the crate: a file or a folder of its `src/`.
    fn has_module(&self, krate: &str, seg: &str) -> bool {
        let src = format!("crates/{krate}/src/{seg}");
        self.paths.contains(&src) || self.paths.contains(&format!("{src}.rs"))
    }
}

/// The repository as it is on disk, `target` and hidden folders left out. A folder is there by the
/// files under it, as in a fresh checkout: an empty one left behind by a move is nothing.
fn tree() -> Tree {
    let root = root();
    let mut tree = Tree::default();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "target" || name.starts_with('.') || entry.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            if entry.path().is_dir() {
                stack.push(entry.path());
            } else {
                tree.add(&entry.path().strip_prefix(&root).expect("under the root").to_string_lossy());
            }
        }
    }
    for file in rust_files(&root.join("crates")) {
        let rel = file.strip_prefix(&root).expect("under the root").to_string_lossy().into_owned();
        for name in functions_of(&read(&file)) {
            tree.define(&rel, &name);
        }
    }
    tree
}

/// Every name that follows `fn ` in `src`.
fn functions_of(src: &str) -> Vec<String> {
    let name = |rest: &str| rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
    src.split("fn ").skip(1).map(name).filter(|n| !n.is_empty()).collect()
}

/// The backticked spans of `text` with their line numbers, fenced blocks left out.
fn spans(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.extend(line.split('`').skip(1).step_by(2).map(|span| (index + 1, span)));
        }
    }
    out
}

/// `span` without a `:12` or `:12-40` suffix.
fn without_line(span: &str) -> &str {
    match span.rsplit_once(':') {
        Some((path, tail)) if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit() || c == '-') => path,
        _ => span,
    }
}

fn has_extension(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or("");
    last.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.chars().all(|c| c.is_ascii_lowercase()))
}

/// Whether the span is a path, and then whether it is missing (the header says what a path is).
fn path_missing(span: &str, tree: &Tree) -> bool {
    let path = without_line(span);
    let chars = path.chars().all(|c| c.is_ascii_alphanumeric() || "_./-".contains(c));
    let starts = path.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    if !chars || !starts || path.contains("..") || !path.contains('/') {
        return false;
    }
    let folder = path.ends_with('/');
    let trimmed = path.trim_end_matches('/');
    let (first, rest) = trimmed.split_once('/').unwrap_or((trimmed, ""));
    if first == "crates" {
        return !tree.paths.contains(trimmed);
    }
    if tree.crates.contains(first) {
        return !tree.paths.contains(&format!("crates/{trimmed}")) && !tree.paths.contains(&format!("crates/{first}/src/{rest}"));
    }
    if matches!(first, "src" | "tests" | "docs") && (folder || has_extension(trimmed)) {
        return !tree.paths.contains(trimmed) && (first == "docs" || !tree.endings.contains(trimmed));
    }
    (folder || trimmed.ends_with(".rs")) && !tree.endings.contains(trimmed)
}

/// `alpheus_x::seg::..`: the crate must exist, and `seg`, when it is a module's name, must be one
/// of its modules. Anything else is not a module path and has no fault.
fn module_fault(span: &str, tree: &Tree) -> Option<String> {
    let mut segments = span.split("::");
    let krate = segments.next()?.strip_prefix("alpheus_").map(|rest| format!("alpheus-{}", rest.replace('_', "-")))?;
    let seg = segments.next()?;
    if !tree.crates.contains(&krate) {
        return Some(format!("no crate {krate}"));
    }
    let named = !seg.is_empty() && seg.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let more = segments.next().is_some();
    (named && more && !tree.has_module(&krate, seg)).then(|| format!("{krate} has no module {seg}"))
}

/// A test's name: `name()` anywhere, or a bare lower-case name under a "Tests" heading.
fn test_named(span: &str, under_tests: bool) -> Option<&str> {
    let ident = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    match span.strip_suffix("()") {
        Some(name) if ident(name) => Some(name),
        None if under_tests && ident(span) && span.contains('_') => Some(span),
        _ => None,
    }
}

/// Whether the last heading at or above `line` starts with "Tests".
fn under_tests(text: &str, line: usize) -> bool {
    let heading = text.lines().take(line).filter(|l| l.starts_with('#')).last().unwrap_or("");
    heading.trim_start_matches('#').trim().starts_with("Tests")
}

/// The words that introduce a test's name when they end the prose before it.
const INTRODUCERS: &[&str] = &["test", "tests", "guardrail", "guardrails", "guard", "guards", "ratchet", "ratchets", "headless", "canary"];
/// What exempts the names of a line: a test the document says does not exist yet.
const NOT_WRITTEN: &str = "(not written)";

/// A lower-case path (`host::a_test`, `a_test`, `a_test()`) as its module, when it has one, and its
/// last name; `None` for anything else, and for a path into a crate, the language or a lint.
fn lower_path(span: &str) -> Option<(Option<&str>, &str)> {
    let path = span.strip_suffix("()").unwrap_or(span);
    let ident = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let parts: Vec<&str> = path.split("::").collect();
    let outside = ["std", "core", "crate", "self", "super", "clippy", "libc"].contains(&parts[0]) || parts[0].starts_with("alpheus_");
    if !parts.iter().all(|p| ident(p)) || parts.len() > 1 && outside {
        return None;
    }
    Some((parts.len().checked_sub(2).map(|i| parts[i]), parts[parts.len() - 1]))
}

/// The cells' column of each backticked span of a table row, by the span's order in the line.
fn columns(line: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut column, mut inside) = (0, false);
    for c in line.trim_start().chars() {
        match c {
            '`' if inside => inside = false,
            '`' => {
                inside = true;
                out.push(column);
            }
            '|' if !inside => column += 1,
            _ => {}
        }
    }
    out
}

/// The test names a document cites that are no function, or not where it says. A name is cited as
/// a test when it is a lower-case identifier with an underscore (a module before it allowed) and:
/// it ends in `()`; or a word of `INTRODUCERS` ends the prose before it ("tests `a`, `b` and `c`":
/// the list goes on through commas, "and", "or" and a parenthesis of paths); or it sits in a table
/// column whose header has such a word; or, with three words or more, in a numbered item that
/// opens with an invariant's number (`1. **I1a.`). Two more faults, wherever the name is: a test
/// directly followed by a parenthesis of paths is a function of none of them, and `module::name`,
/// `name` a function, is in no file with `module` in its path. A line with "(not written)" is
/// not read.
fn cited(name: &str, text: &str, tree: &Tree) -> Vec<String> {
    let mut out = Vec::new();
    let (mut fenced, mut listed, mut invariant) = (false, false, false);
    let mut test_columns: Vec<usize> = Vec::new();
    // The tests of the list being read, waiting for the paths that may follow, and those paths.
    let (mut run, mut paths): (Vec<(usize, String)>, Vec<String>) = (Vec::new(), Vec::new());
    let mut in_paths = false;
    let mut previous_blank = true;
    let settle = |run: &mut Vec<(usize, String)>, paths: &mut Vec<String>, out: &mut Vec<String>| {
        let known: Vec<&String> = paths.iter().filter(|p| !path_missing(p, tree)).collect();
        // The parenthesis is read as the place of the name it follows, not of the whole list.
        for (line, test) in run.last().iter().filter(|(_, t)| !known.is_empty() && !known.iter().any(|p| tree.defined_in(t, p))) {
            out.push(format!("{name}:{line}: `{test}` is a function of none of the files named after it"));
        }
        run.clear();
        paths.clear();
    };
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let blank = line.trim().is_empty();
        if fenced || blank || line.starts_with('#') || line.trim_start().starts_with("```") {
            settle(&mut run, &mut paths, &mut out);
            (listed, in_paths, previous_blank) = (false, false, true);
            if blank || line.starts_with('#') {
                invariant = false;
                test_columns.clear();
            }
            continue;
        }
        let trimmed = line.trim_start();
        let table = trimmed.starts_with('|');
        if table && previous_blank {
            let has = |cell: &str| cell.to_lowercase().split(|c: char| !c.is_ascii_alphabetic()).any(|w| INTRODUCERS.contains(&w));
            test_columns = trimmed.split('|').enumerate().filter(|(_, cell)| has(cell)).map(|(i, _)| i).collect();
        }
        let numbered = trimmed.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if numbered || line.starts_with("**I") {
            let head = trimmed.split_once("**I").map_or("", |(_, rest)| rest);
            invariant = head.starts_with(|c: char| c.is_ascii_digit());
        }
        previous_blank = false;
        let exempt = line.contains(NOT_WRITTEN);
        let cells = if table { columns(line) } else { Vec::new() };
        let pieces: Vec<&str> = line.split('`').collect();
        for (at, span) in pieces.iter().enumerate().skip(1).step_by(2) {
            let gap = pieces[at - 1].trim();
            let last = gap.rsplit(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("").to_lowercase();
            let separator = matches!(gap.trim_start_matches(')').trim(), "," | "and" | ", and" | "or" | ";" | "");
            if in_paths {
                if gap.contains(')') {
                    in_paths = false;
                    settle(&mut run, &mut paths, &mut out);
                    listed = listed && separator && at > 1;
                } else {
                    paths.push(span.to_string());
                    continue;
                }
            }
            if at == 1 && !table && gap.is_empty() && listed {
                // A list that wraps: the line before ended on a separator.
            } else if INTRODUCERS.contains(&last.as_str()) && gap.ends_with(|c: char| c.is_ascii_alphabetic()) {
                listed = true;
            } else if gap.ends_with('(') && !run.is_empty() && span.contains('/') {
                in_paths = true;
                paths.push(span.to_string());
                continue;
            } else if !(listed && separator && (at > 1 || gap.is_empty())) {
                listed = false;
                settle(&mut run, &mut paths, &mut out);
            } else if gap.contains(';') {
                settle(&mut run, &mut paths, &mut out);
            }
            let Some((module, test)) = lower_path(span) else { continue };
            if exempt || !test.contains('_') {
                continue;
            }
            let column = table && cells.get(at / 2).is_some_and(|c| test_columns.contains(c));
            let asked = span.ends_with("()") || listed || column || invariant && test.matches('_').count() >= 2;
            if !tree.functions.contains(test) {
                if asked {
                    out.push(format!("{name}:{}: `{span}` is no function", index + 1));
                }
                continue;
            }
            if module.is_some_and(|m| !tree.places.is_empty() && !tree.defined_under(test, m)) {
                out.push(format!("{name}:{}: `{span}`: `{test}` is in no file of a module `{}`", index + 1, module.unwrap_or("")));
            }
            run.push((index + 1, test.to_string()));
        }
        let tail = pieces.last().map_or("", |t| t.trim());
        if pieces.len() % 2 == 1 && !matches!(tail, "," | "and" | ", and" | "or") && !(in_paths && !tail.contains(')')) {
            if in_paths || !tail.starts_with('(') {
                in_paths = false;
                settle(&mut run, &mut paths, &mut out);
            }
            // "(the test" at the end of a line introduces the name that opens the next.
            let word = tail.rsplit(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("").to_lowercase();
            listed = INTRODUCERS.contains(&word.as_str());
        }
    }
    settle(&mut run, &mut paths, &mut out);
    out
}

/// The faults of one document: stale paths, stale module paths, the test names it cites that are
/// no function (`cited`) and, in a crate's page (`tests` set), any bare name under "Tests".
pub fn faults(name: &str, text: &str, tree: &Tree, tests: bool) -> Vec<String> {
    let mut out = cited(name, text, tree);
    for (line, span) in spans(text) {
        if path_missing(span, tree) {
            out.push(format!("{name}:{line}: `{span}` is no file or folder"));
        }
        if let Some(fault) = module_fault(span, tree) {
            out.push(format!("{name}:{line}: `{span}`: {fault}"));
        }
        let fault = format!("{name}:{line}: `{span}` is no function");
        match test_named(span, under_tests(text, line)) {
            Some(test) if tests && !tree.functions.contains(test) && !out.contains(&fault) => out.push(fault),
            _ => {}
        }
    }
    out
}

/// The Unreleased section of the changelog: from its heading to the next `## `.
fn unreleased(changelog: &str) -> &str {
    let Some(start) = find_word(changelog, "## Unreleased") else { return "" };
    let body = &changelog[start + 3..];
    body.find("\n## ").map_or(body, |end| &body[..end])
}

fn markdown_in(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    out.sort();
    out
}

/// The crates' folders, sorted.
fn crate_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        std::fs::read_dir(root().join("crates")).expect("crates/").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    out.sort();
    out
}

#[test]
fn the_living_documents_name_only_what_exists() {
    let root = root();
    let tree = tree();
    let mut files: Vec<PathBuf> = ["README.md", "AGENTS.md", "CONTRIBUTING.md"].iter().map(|f| root.join(f)).collect();
    files.extend(markdown_in(&root.join("docs")));
    files.extend(markdown_in(&root.join("docs/features")));
    assert!(files.len() > 40, "the documents were not found: {}", files.len());
    let mut found = faults("CHANGELOG.md", unreleased(&read(&root.join("CHANGELOG.md"))), &tree, false);
    for file in files {
        let name = file.strip_prefix(&root).expect("under the root").to_string_lossy().into_owned();
        found.extend(faults(&name, &read(&file), &tree, false));
    }
    for page in crate_dirs().iter().map(|dir| dir.join("AGENTS.md")).filter(|page| page.is_file()) {
        let name = page.strip_prefix(&root).expect("under the root").to_string_lossy().into_owned();
        found.extend(faults(&name, &read(&page), &tree, true));
    }
    // A crate's map: its tree is fenced, so not read here (`map.rs` holds it); the words around it are.
    for page in crate_dirs().iter().map(|dir| dir.join("MAP.md")).filter(|page| page.is_file()) {
        let name = page.strip_prefix(&root).expect("under the root").to_string_lossy().into_owned();
        found.extend(faults(&name, &read(&page), &tree, false));
    }
    assert!(found.is_empty(), "{} stale names; give each its present place, or say what is true now:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_crate_has_a_short_page_for_agents() {
    let mut found = Vec::new();
    let dirs = crate_dirs();
    assert!(dirs.len() > 30, "the crates were not found: {}", dirs.len());
    for dir in dirs {
        let name = dir.file_name().expect("a folder").to_string_lossy().into_owned();
        match std::fs::read_to_string(dir.join("AGENTS.md")) {
            Err(_) => found.push(format!("crates/{name}/AGENTS.md is missing")),
            Ok(text) if text.lines().count() > CRATE_PAGE_LINES => {
                found.push(format!("crates/{name}/AGENTS.md has {} lines, over {CRATE_PAGE_LINES}", text.lines().count()));
            }
            Ok(_) => {}
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_stale_path_a_stale_module_and_a_lost_test_are_reported() {
    let tree = Tree::of(
        &[
            "crates/alpheus-bar/src/run.rs",
            "crates/alpheus-bar/src/painter/mod.rs",
            "crates/alpheus-bar/tests/",
            "docs/tour.md",
            "tests/vm/run.sh",
        ],
        &["a_kept_test"],
    );
    let good = "`crates/alpheus-bar/src/run.rs:12` `painter/mod.rs` `alpheus-bar/run.rs` `alpheus-bar/tests/` `src/painter/` `docs/tour.md`\n\
                `tests/vm/run.sh` `alpheus_bar::run::spawn` `alpheus_bar::Bar` `crates/<name>/src/x.rs` `mod.rs` `/proc/self/stat` `a/b`\n\
                ```\n`crates/gone/` in a fenced block\n```\n## Tests\n`a_kept_test` `a_kept_test()` `plain`\n";
    assert_eq!(faults("good.md", good, &tree, true), Vec::<String>::new());
    let stale = "`crates/alpheus-daemon/src/shell/run.rs` `shell/run.rs:40-52` `alpheus-bar/shell.rs` `src/shell/` `docs/gone.md`\n\
                 `tests/gone.sh` `features/wifi/` `alpheus_voice::model::Take` `alpheus_bar::shell::run::spawn` `a_lost_test()`\n\
                 ## Tests\n`another_lost_test`\n";
    let found = faults("stale.md", stale, &tree, true);
    assert_eq!(found.len(), 11, "{found:#?}");
    assert!(found[2].starts_with("stale.md:1: `shell/run.rs:40-52`"), "the line and the span are named: {}", found[2]);
    assert!(
        found.iter().any(|f| f.ends_with("no crate alpheus-voice")) && found.iter().any(|f| f.ends_with("alpheus-bar has no module shell"))
    );
    assert_eq!(faults("stale.md", stale, &tree, false).len(), 10, "a bare name under Tests is read in a crate's page only");
    assert_eq!(unreleased("# Log\n\n## Unreleased\n\n`src/new.rs`\n\n## [0.1.0]\n\n`src/old.rs`\n").trim(), "Unreleased\n\n`src/new.rs`");
}

#[test]
fn a_cited_test_that_is_no_function_or_not_where_it_is_said_is_reported() {
    let tree = Tree::of(&["docs/tour.md"], &[])
        .with("crates/alpheus-bar/src/host/tests.rs", "a_kept_test")
        .with("crates/alpheus-bar/tests/guards.rs", "a_guard_holds");
    let good = "Source: tests `a_kept_test` (`host/tests.rs`), `host::a_kept_test` and `a_guard_holds`; the key `some_config_key` stays.\n\n\
                | Part | Guard |\n|---|---|\n| `some_key_here` | `a_guard_holds` (`tests/guards.rs`) |\n\n\
                1. **I1. One.** `host::a_kept_test`; `a_test_of_the_plan` (not written)\n\nThe protocol `zwlr_some_manager_v1` and `std::mem::take`.\n";
    assert_eq!(cited("good.md", good, &tree), Vec::<String>::new());
    let stale = "The tests `a_lost_test`, `a_kept_test` and `another_lost_one` hold it, and `a_lost_call()` too.\n\n\
                 | Part | Guard |\n|---|---|\n| `x_y` | `a_lost_guard` |\n\n\
                 1. **I2. Two.** `a_lost_invariant_test`. (enforced)\n\n\
                 The guardrail `a_kept_test` (`tests/guards.rs`) and `painter::a_kept_test` moved (the test\n`a_wrapped_lost_test` says so).\n";
    let found = cited("stale.md", stale, &tree);
    let lost = ["a_lost_test", "another_lost_one", "a_lost_call()", "a_lost_guard", "a_lost_invariant_test", "a_wrapped_lost_test"];
    for name in lost {
        assert!(found.iter().any(|f| f.ends_with(&format!("`{name}` is no function"))), "{name}: {found:#?}");
    }
    assert!(found.contains(&"stale.md:9: `a_kept_test` is a function of none of the files named after it".to_string()), "{found:#?}");
    assert!(
        found.contains(&"stale.md:9: `painter::a_kept_test`: `a_kept_test` is in no file of a module `painter`".to_string()),
        "{found:#?}"
    );
    assert_eq!(found.len(), 8, "{found:#?}");
}
