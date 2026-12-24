//! Ratchets: what is not tidied yet cannot get worse. Each figure is today's count and only goes
//! down; a count that differs from its constant fails, higher or lower. See docs/ARCHITECTURE.md,
//! "When code is tidied".

use std::path::{Path, PathBuf};

#[path = "support/code.rs"]
mod code;
use code::{blanked, production_code, production_code_without_comments};
#[path = "support/files.rs"]
mod files;
use files::files_under;
#[path = "ratchets/long_functions.rs"]
mod long_functions;
use long_functions::{CEILING, LONG, SLACK, TABLES};
#[path = "ratchets/feature_paths.rs"]
mod feature_paths;
#[path = "ratchets/file_order.rs"]
mod file_order;
#[path = "ratchets/folder_width.rs"]
mod folder_width;
#[path = "ratchets/functions.rs"]
mod functions;
#[path = "ratchets/inline_tests.rs"]
mod inline_tests;
#[path = "ratchets/listed.rs"]
mod listed;
#[path = "ratchets/module_paths.rs"]
mod module_paths;
#[path = "ratchets/names.rs"]
mod names;
#[path = "ratchets/nesting.rs"]
mod nesting;
#[path = "ratchets/reexports.rs"]
mod reexports;
#[path = "ratchets/test_layout.rs"]
mod test_layout;
#[path = "ratchets/test_places.rs"]
mod test_places;
#[path = "ratchets/type_files.rs"]
mod type_files;
#[path = "ratchets/visibility.rs"]
mod visibility;
use feature_paths::{deep_paths, feature_of, pub_mods, top_mods};
#[path = "ratchets/app_free_fns.rs"]
mod app_free_fns;
#[path = "ratchets/app_methods.rs"]
mod app_methods_by_file;
#[path = "ratchets/app_not_renamed.rs"]
mod app_not_renamed;
#[path = "ratchets/feature_pairs.rs"]
mod feature_pairs;
#[path = "ratchets/features_name_app.rs"]
mod features_name_app;
#[path = "ratchets/features_name_startup.rs"]
mod features_name_startup;
#[path = "ratchets/features_touch.rs"]
mod features_touch;
#[path = "ratchets/leaf_crates.rs"]
mod leaf_crates;
#[path = "ratchets/map_routing.rs"]
mod map_routing;
use app_methods_by_file::{APP_METHODS_BY_FILE, app_methods_by_file as per_file, daemon_sources, differences};

/// Fields of `App` that are not a feature's object.
const APP_FIELDS: usize = 36;
/// Methods in the `impl App` blocks.
const APP_METHODS: usize = 326;
/// `pub mod` and `pub(crate) mod` items at the top level of the features' `mod.rs` files (33), and
/// the modules of the features' crates that the daemon's production code reaches from outside the
/// feature's own glue (3: `media::popup`, `captures::output::record`, `launcher::files::preview`).
/// 2026-12-23: 49 at the end of wave F counted the modules a `mod.rs` re-exported from its crate
/// (16); with the re-exports gone 33 saw none of the crates. A crate's own `pub mod`s are not the
/// measure: its boundary makes `pub` what was private to the feature (55 of them).
const FEATURE_PUB_MODS: usize = 36;
/// Paths into a submodule of another feature, in the daemon's production code: `crate::features::<f>::<m>`
/// with `<m>` a submodule of `<f>`'s glue, and `alpheus_<crate>::<root>::<m>` with `<m>` a module
/// below a root of `<f>`'s crate (`leaf_crates.rs` says which feature a root is). A feature's glue
/// naming its own crate is not counted. 2026-12-23: 48 at the end of wave F, of which 40 are into
/// a glue; 40 was the count gone blind to the crates when the re-exports went, 53 the count with
/// its sight back (it also sees four paths of `startup/` that named a crate before wave F's end and
/// `quick`'s `wifi`, a feature of its own while re-exported), 48 after five of them took a front door,
/// 47 after the captures' mail took one.
const DEEP_PATHS: usize = 47;
/// `.rs` files at the root of the daemon's `src/`.
const ROOT_FILES: usize = 4;

fn daemon() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The features of `features/`, each with its entry file: `features/<name>/mod.rs` for a folder,
/// `features/<name>.rs` for a feature that is one file (`features/mod.rs`, the list, is none).
/// A feature folder without a `mod.rs` fails.
fn feature_entries() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(daemon().join("src/features")).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            let file = path.join("mod.rs");
            assert!(file.is_file(), "features/{name}/ has no mod.rs: a feature is a folder with a mod.rs");
            out.push((name, file));
        } else if name != "mod" && path.extension().is_some_and(|x| x == "rs") {
            out.push((name, path));
        }
    }
    out
}

/// Whether `name` is a feature of `features/`: a folder, or one file.
fn is_a_feature(name: &str) -> bool {
    let features = daemon().join("src/features");
    features.join(name).is_dir() || features.join(format!("{name}.rs")).is_file()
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
    let text = std::fs::read_to_string(daemon().join("src/wayland/app/mod.rs")).unwrap();
    check("App's fields", app_fields(&production_code_without_comments(&text)), APP_FIELDS, "put it on the feature's object");
}

/// What `startup/route` holds on `App` for the features that are leaves: one mapper, `map_<feature>`,
/// and nothing else of that feature (the dispatch sites call the leaf's field). The failed-units
/// feature keeps its bus orchestration there (the user manager's count is not a leaf's decision);
/// its figure only goes down.
const ROUTE_FAILED_METHODS: usize = 9;

#[test]
fn the_route_holds_one_mapper_per_leaf() {
    let dir = daemon().join("src/startup/route");
    let mut by_feature: std::collections::BTreeMap<String, usize> = Default::default();
    for file in ["outs.rs", "shield.rs"] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let prod = text.split("\n#[cfg(test)]").next().unwrap();
        for line in prod.lines().filter(|l| l.starts_with("    ") && !l.starts_with("     ")) {
            let Some(name) = line.trim().split("fn ").nth(1).and_then(|r| r.split('(').next()).filter(|_| line.contains("fn ")) else {
                continue;
            };
            let feature = name.strip_prefix("map_").unwrap_or(name);
            let feature = if feature.starts_with("failed") || feature.ends_with("failed") { "failed" } else { feature };
            *by_feature.entry(feature.to_string()).or_default() += 1;
        }
    }
    for (feature, n) in &by_feature {
        let ceiling = if feature == "failed" { ROUTE_FAILED_METHODS } else { 1 };
        assert!(
            *n <= ceiling,
            "startup/route: {n} methods of `{feature}` on App, over {ceiling}: the dispatch site calls the leaf's field and maps its Out with one `map_{feature}`"
        );
    }
    assert_eq!(by_feature.get("failed").copied().unwrap_or(0), ROUTE_FAILED_METHODS, "lower ROUTE_FAILED_METHODS to the figure found");
}

/// The traits `App` implements: the root's own seams and the handlers the toolkit and the Wayland
/// dispatch ask for. A new local trait is a way round `app_gets_no_new_method`.
const APP_TRAITS: &[&str] = &[
    "Applier",
    "DeferredRedraw",
    "WindowsFeed",
    "ProvidesRegistryState",
    "CompositorHandler",
    "DataDeviceHandler",
    "DataOfferHandler",
    "DataSourceHandler",
    "Dispatch",
    "KeyboardHandler",
    "LayerShellHandler",
    "OutputHandler",
    "PointerHandler",
    "PopupHandler",
    "SeatHandler",
    "ShmHandler",
    "WindowHandler",
];

/// The traits of the `impl <Trait> for App {` blocks of `code` that `APP_TRAITS` does not list.
fn unlisted_app_traits(code: &str) -> Vec<String> {
    code.lines()
        .filter_map(|l| {
            l.strip_prefix("impl ")?.strip_suffix(" {")?.rsplit_once(" for ").filter(|(_, ty)| *ty == "App" || ty.ends_with("::App"))
        })
        .map(|(tr, _)| tr.split('<').next().unwrap_or(tr).rsplit("::").next().unwrap_or(tr).to_string())
        .filter(|name| !APP_TRAITS.contains(&name.as_str()))
        .collect()
}

#[test]
fn app_gets_no_new_trait() {
    let mut unlisted = Vec::new();
    for (path, text) in daemon_sources(&daemon()) {
        unlisted.extend(unlisted_app_traits(&text).into_iter().map(|t| format!("{t} in {path}")));
    }
    assert!(
        unlisted.is_empty(),
        "a trait on App is a method count the ratchet cannot see: {unlisted:?}: implement it on the feature's object, or list it in APP_TRAITS with a reason"
    );
}

#[test]
fn the_trait_ratchet_bites() {
    assert_eq!(unlisted_app_traits("impl Dispatch<X, ()> for App {\nimpl crate::startup::WindowsFeed for App {\n"), Vec::<String>::new());
    assert_eq!(unlisted_app_traits("impl MyNewSeam for App {\n    fn x(&self) {}\n"), ["MyNewSeam"]);
}

#[test]
fn app_gets_no_new_method() {
    let found = per_file(&daemon_sources(&daemon()));
    let methods: usize = found.iter().map(|(_, n)| n).sum();
    check("App's methods", methods, APP_METHODS, "put it on the object it is about, or free one first");
    let said = differences(&found, APP_METHODS_BY_FILE);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    let rows: usize = APP_METHODS_BY_FILE.iter().map(|(_, n)| n).sum();
    assert_eq!(rows, APP_METHODS, "the rows of APP_METHODS_BY_FILE add up to {rows}, not APP_METHODS");
    assert!(APP_METHODS_BY_FILE.windows(2).all(|w| w[0].0 < w[1].0), "APP_METHODS_BY_FILE is sorted by path");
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

/// A text where `#[cfg(any(test, ...))]` reads as `#[cfg(test)]`: a fake gated by `test` or a
/// `testing` feature is test code to the ratchets, as it is to the reader.
fn test_gated(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("#[cfg(any(test") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(']').map_or(rest.len(), |i| at + i + 1);
        out.push_str("#[cfg(test)]");
        rest = &rest[end..];
    }
    out + rest
}

/// The blanked production code of a file: test items gone, comments and literals spaces.
fn production_view(text: &str) -> String {
    blanked(&production_code(&test_gated(text)))
}

/// The production functions of a file, in order of appearance, with their length: the lines from
/// the one holding `fn name` to the closing brace, both included. Braces are matched in the blanked
/// text, so a comment or a literal never moves them. A function without a body and an `fn(...)`
/// pointer type are not functions; a nested function counts for itself and in its parent. A
/// `#[cfg(test)]` item inside a function is not part of its length (`rank_tools` in
/// `alpheus-launcher/state/launcher/rank.rs` is 61 source lines and needs no entry).
fn function_lengths(text: &str) -> Vec<(String, usize)> {
    let view = production_view(text);
    functions::spans(&view)
        .into_iter()
        .map(|f| {
            let lines = 1 + view.as_bytes()[f.name_start - 1..f.close].iter().filter(|c| **c == b'\n').count();
            (view[f.name_start..f.name_end].to_string(), lines)
        })
        .collect()
}

fn workspace() -> PathBuf {
    daemon().join("../..")
}

/// The file a `#[path = "x.rs"]` attribute names, from the attribute's own text.
fn path_attribute(attribute: &str) -> Option<&str> {
    let rest = attribute.strip_prefix("#[path")?.trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    rest.split_once('"').map(|(p, _)| p)
}

/// A `/`-joined path with its `.` and `..` segments resolved.
fn normalised(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out.join("/")
}

/// The files and folders (workspace-relative, `/`-joined) that a `#[cfg(test)] mod name;` of this
/// file declares: `name.rs`, `name/mod.rs` and everything under `name/`.
fn declared_test_modules(rel: &str, text: &str) -> Vec<String> {
    let view = blanked(text);
    let stem = Path::new(rel).file_stem().unwrap().to_string_lossy().into_owned();
    let dir = Path::new(rel).parent().unwrap().to_string_lossy().into_owned();
    let base = if matches!(stem.as_str(), "mod" | "lib" | "main") { dir } else { format!("{dir}/{stem}") };
    let mut found = Vec::new();
    for (at, _) in view.match_indices("#[cfg(test)]") {
        let mut rest = view[at + "#[cfg(test)]".len()..].trim_start();
        let mut path = None;
        while rest.starts_with("#[") {
            let Some(end) = rest.find(']') else { break };
            let at = view.len() - rest.len();
            path = path.or_else(|| path_attribute(&text[at..at + end]));
            rest = rest[end + 1..].trim_start();
        }
        let rest = rest
            .strip_prefix("pub")
            .map_or(rest, |r| r.strip_prefix(|c| c == '(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)))
            .trim_start();
        if let Some(name) = rest.strip_prefix("mod ").and_then(|r| r.split_once(';')).map(|(n, _)| n.trim()) {
            let at_path =
                path.map(|p| normalised(&format!("{}/{}", Path::new(rel).parent().unwrap().to_string_lossy(), p.trim_end_matches(".rs"))));
            found.push(at_path.unwrap_or_else(|| format!("{base}/{name}")));
        }
    }
    found
}

/// Every production file of the workspace (workspace path, text), in path order. A test file is
/// one named `tests.rs`, one under a `tests/` folder, or one a `#[cfg(test)] mod name;` declares.
/// `only` limits the walk to one crate's folder name.
fn production_files(only: Option<&str>) -> Vec<(String, String)> {
    let root = workspace();
    let mut files = Vec::new();
    for krate in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
        if only.is_some_and(|name| krate.file_name() != name) {
            continue;
        }
        let src = krate.path().join("src");
        if src.is_dir() {
            for (path, text) in files_under(&src) {
                let rel = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                files.push((rel, text));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let declared: Vec<String> = files.iter().flat_map(|(rel, text)| declared_test_modules(rel, text)).collect();
    let is_test = |rel: &str| {
        let no_ext = rel.strip_suffix(".rs").unwrap_or(rel);
        files::is_test_file(Path::new(rel))
            || declared.iter().any(|d| no_ext == d || no_ext == format!("{d}/mod") || rel.starts_with(&format!("{d}/")))
    };
    files.retain(|(rel, _)| !is_test(rel));
    files
}

/// Every production file of the workspace, read once for all the ratchets of the binary.
fn all_production_files() -> &'static [(String, String)] {
    static FILES: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| production_files(None))
}

/// Every `.rs` file under `crates/*/src`, tests included (workspace path, text), read once.
fn all_source_files() -> &'static [(String, String)] {
    static FILES: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| {
        let root = workspace();
        let mut files = Vec::new();
        for krate in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
            let src = krate.path().join("src");
            if src.is_dir() {
                for (path, text) in files_under(&src) {
                    files.push((path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), text));
                }
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files
    })
}

/// Every production function of the workspace: (workspace path, name, lines), in file order.
fn production_functions() -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    for (rel, text) in all_production_files() {
        out.extend(function_lengths(text).into_iter().map(|(name, n)| (rel.clone(), name, n)));
    }
    out
}

/// The listed figures of one function name in one file, longest first.
fn listed(path: &str, name: &str) -> Vec<usize> {
    let mut v: Vec<usize> = LONG.iter().filter(|e| e.0 == path && e.1 == name).map(|e| e.2).collect();
    v.extend(TABLES.iter().filter(|e| e.0 == path && e.1 == name).map(|e| e.2));
    v.sort_unstable_by(|a, b| b.cmp(a));
    v
}

/// The real lengths of one function name in one file, longest first.
fn lengths(all: &[(String, String, usize)], path: &str, name: &str) -> Vec<usize> {
    let mut v: Vec<usize> = all.iter().filter(|f| f.0 == path && f.1 == name).map(|f| f.2).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v
}

#[test]
fn no_function_is_longer_than_its_ceiling() {
    let all = production_functions();
    let mut over = Vec::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (path, name, _) in &all {
        if seen.contains(&(path.as_str(), name.as_str())) {
            continue;
        }
        seen.push((path, name));
        let (real, own) = (lengths(&all, path, name), listed(path, name));
        for (k, n) in real.iter().enumerate() {
            let figure = own.get(k).copied().unwrap_or(CEILING);
            if *n > figure {
                over.push(format!("{path}: fn {name} has {n} lines, over {figure}: cut it into named steps, never raise the figure"));
            }
        }
    }
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_long_function_lists_hold_no_stale_entry() {
    let all = production_functions();
    let mut stale = Vec::new();
    let mut entries: Vec<(&str, &str)> = LONG.iter().map(|e| (e.0, e.1)).chain(TABLES.iter().map(|e| (e.0, e.1))).collect();
    entries.sort_unstable();
    entries.dedup();
    for (path, name) in entries {
        let (real, own) = (lengths(&all, path, name), listed(path, name));
        for (k, figure) in own.iter().enumerate() {
            match real.get(k) {
                None => stale.push(format!("{path}: fn {name} is listed at {figure} but is gone: remove the entry")),
                Some(n) if *n <= CEILING => stale.push(format!("{path}: fn {name} has {n} lines, at most {CEILING}: remove the entry")),
                Some(n) if *figure > n + SLACK => {
                    stale.push(format!("{path}: fn {name} has {n} lines, listed at {figure}: lower it to {n}"));
                }
                Some(_) => {}
            }
        }
    }
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

/// Every ratchet over production code (long functions, nesting, inline tests, file order, ...)
/// reads `production_files`: it must see every crate of the workspace, not the daemon alone.
#[test]
fn the_production_walk_sees_every_crate() {
    for krate in std::fs::read_dir(workspace().join("crates")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()) {
        let prefix = format!("crates/{krate}/src/");
        assert!(all_production_files().iter().any(|(rel, _)| rel.starts_with(&prefix)), "no production file under {prefix}");
    }
}

#[test]
fn a_test_module_with_a_path_attribute_is_read_where_the_attribute_points() {
    let text = "fn f() {}\n#[cfg(test)]\n#[path = \"verb_tests.rs\"]\nmod tests;\n#[cfg(test)]\nmod plain;\n";
    assert_eq!(
        declared_test_modules("crates/c/src/popup/verb.rs", text),
        ["crates/c/src/popup/verb_tests", "crates/c/src/popup/verb/plain"]
    );
    assert_eq!(normalised("a/b/../c/./d"), "a/c/d");
}

#[test]
fn a_function_is_measured_from_its_name_to_its_closing_brace() {
    let text = "/// doc\npub fn a(x: [u8; 4]) -> u8 {\n    // a } in a comment\n    let s = \"}\";\n    0\n}\ntrait T {\n    fn none(&self);\n}\nfn b(f: fn(u8) -> u8) {}\n";
    assert_eq!(function_lengths(text), [("a".to_string(), 5), ("b".to_string(), 1)]);
}

#[test]
fn a_test_item_is_not_measured_and_a_nested_function_counts_twice() {
    let text = "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\nfn outer() {\n    fn inner() {\n    }\n}\n";
    assert_eq!(function_lengths(text), [("outer".to_string(), 4), ("inner".to_string(), 2)]);
}

/// The folder of the module a `use` path names in a workspace crate (`alpheus_timer::poweroff`
/// is `crates/alpheus-timer/src/poweroff`), and the file that holds it, when it is a module: a
/// type, a function or a constant has neither `<path>.rs` nor `<path>/mod.rs`.
fn crate_module(path: &[String]) -> Option<(PathBuf, PathBuf)> {
    let dir = path[1..].iter().fold(daemon().join("..").join(path[0].replace('_', "-")).join("src"), |d, s| d.join(s));
    let file = [dir.with_extension("rs"), dir.join("mod.rs"), dir.join("lib.rs")].into_iter().find(|f| f.is_file())?;
    Some((dir, file))
}

/// The modules a `mod.rs` re-exports from a workspace crate, by the name it gives each: `pub use
/// poweroff::{lockscreen, shutdown}` after `use alpheus_timer::poweroff;`, `pub use alpheus_displays::control;`.
/// A glob re-exports every public module of the one it names.
fn reexported_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for u in feature_paths::crate_uses(text).into_iter().filter(|u| u.public) {
        if u.name != "*" {
            out.extend(crate_module(&u.path).map(|_| u.name));
        } else if let Some((_, file)) = crate_module(&u.path[..u.path.len() - 1]) {
            let text = std::fs::read_to_string(file).unwrap();
            out.extend(top_mods(&text).into_iter().filter(|(public, _)| *public).map(|(_, m)| m));
        }
    }
    out
}

/// The modules below a folder: a file `<m>.rs`, a folder, or a `mod <m>` that `text`, its `mod.rs`,
/// declares (an inline one, or a `#[path]` one) or re-exports from a workspace crate.
fn modules_below(dir: &Path, text: &str) -> Vec<String> {
    let mut mods: Vec<String> = top_mods(text).into_iter().map(|(_, m)| m).chain(reexported_modules(text)).collect();
    for sub in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = sub.path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() || path.extension().is_some_and(|x| x == "rs") {
            mods.push(stem);
        }
    }
    mods
}

/// The features that are only a re-export in `features/mod.rs` (`pub use alpheus_quick::details::wifi;`):
/// the name, the module's folder and file in its crate, and the feature it belongs to, the one whose
/// `mod.rs` uses the nearest module above it (`quick`, which has `use alpheus_quick::details;`).
fn reexported_features() -> Vec<(String, PathBuf, PathBuf, Option<String>)> {
    let features = daemon().join("src/features");
    let root = std::fs::read_to_string(features.join("mod.rs")).unwrap();
    let mut out = Vec::new();
    for u in feature_paths::crate_uses(&root).into_iter().filter(|u| u.public) {
        let Some((dir, file)) = crate_module(&u.path) else { continue };
        let mut owner: Option<(usize, String)> = None;
        for (name, entry) in feature_entries() {
            let text = std::fs::read_to_string(entry).unwrap_or_default();
            let near = feature_paths::crate_uses(&text).into_iter().filter(|o| u.path.starts_with(&o.path)).map(|o| o.path.len()).max();
            if near.is_some_and(|n| owner.as_ref().is_none_or(|(best, was)| (n, was) > (*best, &name))) {
                owner = near.map(|n| (n, name));
            }
        }
        out.push((u.name, dir, file, owner.map(|(_, name)| name)));
    }
    out
}

/// Each feature's submodules: a file `features/<f>/<m>.rs`, a folder, a `mod <m>` that its entry
/// file declares (an inline one, or a `#[path]` one), or a module it re-exports from its family crate.
/// A feature that is only a re-export of `features/mod.rs` has the submodules of the module it
/// names. A feature folder without a `mod.rs` fails (`feature_entries`).
fn submodules() -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for (name, entry) in feature_entries() {
        let text = std::fs::read_to_string(entry).unwrap();
        out.push((name.clone(), modules_below(&daemon().join("src/features").join(name), &text)));
    }
    for (name, dir, file, _) in reexported_features() {
        out.push((name, modules_below(&dir, &std::fs::read_to_string(file).unwrap())));
    }
    out.extend(leaf_crates::submodules(leaf_crates::roots()));
    out
}

/// Every deep path of the daemon's production code, as (feature, submodule): a submodule of a
/// feature's glue by its name, one of its crate by its full path (`alpheus_status::media::popup`).
fn all_deep_paths() -> Vec<(String, String)> {
    let known = submodules();
    let is_submodule = |f: &str, m: &str| known.iter().any(|(name, mods)| name == f && mods.iter().any(|x| x == m));
    production_files(Some("alpheus-daemon")).iter().flat_map(|(rel, text)| deep_paths(rel, text, feature_of(rel), &is_submodule)).collect()
}

/// The modules of the features' crates that the daemon reaches from outside the feature's own
/// glue, each once: what a `mod.rs` re-exported for the others before the re-exports went.
fn reached_in_crates() -> usize {
    let mut reached: Vec<(String, String)> = all_deep_paths().into_iter().filter(|(_, m)| m.starts_with("alpheus_")).collect();
    reached.sort();
    reached.dedup();
    reached.len()
}

#[test]
fn a_module_re_exported_from_a_workspace_crate_is_a_submodule_and_a_type_is_not() {
    let text =
        "use alpheus_base as base;\npub use base::{log, sys::clock as time};\npub(crate) use alpheus_base::log::write;\nuse base::text;\n";
    assert_eq!(reexported_modules(text), ["log", "time"]);
    // The tree's own: the timer's shutdown countdown and the feature that is only a re-export.
    let known = submodules();
    let has = |f: &str, m: &str| known.iter().any(|(name, mods)| name == f && mods.iter().any(|x| x == m));
    assert!(has("timer", "app") && !has("timer", "Timer"));
    for (name, _, _, owner) in reexported_features() {
        assert!(owner.is_some() && !daemon().join("src/features").join(&name).exists(), "{name} is a re-export of a feature's crate");
    }
}

#[test]
fn features_get_no_new_public_submodule() {
    let mut found = 0;
    for (_, entry) in feature_entries() {
        let text = std::fs::read_to_string(&entry).unwrap_or_else(|_| panic!("{entry:?} has no mod.rs"));
        found += pub_mods(&text) + reexported_modules(&text).len();
    }
    found += reached_in_crates();
    check("the features' public submodules", found, FEATURE_PUB_MODS, "keep it private and re-export what other features use");
}

#[test]
fn features_get_no_new_deep_path_into_another() {
    let known = submodules();
    let is_submodule = |f: &str, m: &str| known.iter().any(|(name, mods)| name == f && mods.iter().any(|x| x == m));
    let found: usize = production_files(Some("alpheus-daemon"))
        .iter()
        .map(|(rel, text)| deep_paths(rel, text, feature_of(rel), &is_submodule).len())
        .sum();
    check(
        "deep paths into another feature",
        found,
        DEEP_PATHS,
        "use what the feature re-exports from its mod.rs, or move the shared part down",
    );
}

#[test]
fn two_features_never_come_to_depend_on_each_other() {
    let files: Vec<(String, String)> = production_files(Some("alpheus-daemon"))
        .into_iter()
        .filter(|(rel, _)| rel.starts_with("crates/alpheus-daemon/src/features/"))
        .collect();
    // A feature that is only a re-export is the feature it belongs to: `features::wifi` is quick's.
    let renamed = reexported_features();
    let folded = |name: &str| renamed.iter().find(|(n, ..)| n == name).and_then(|(.., owner)| owner.clone());
    let is_feature = |name: &str| is_a_feature(name) || folded(name).is_some();
    let edges: Vec<(String, String)> = feature_pairs::edges(&files, &is_feature)
        .into_iter()
        .map(|(from, to)| (from, folded(&to).unwrap_or(to)))
        .filter(|(from, to)| from != to)
        .collect();
    let found = feature_pairs::pairs(&edges);
    let said = feature_pairs::differences(&found, feature_pairs::PAIRS);
    assert!(said.is_empty(), "\n{}", said.join("\n"));
    assert!(feature_pairs::PAIRS.windows(2).all(|w| w[0] < w[1]) && feature_pairs::PAIRS.iter().all(|(a, b)| a < b), "PAIRS is sorted");
}
