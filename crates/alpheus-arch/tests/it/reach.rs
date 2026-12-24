//! Which test code cargo compiles: the files reachable from a crate's roots through `mod`
//! declarations, with no `cfg` on the chain that is false in a test build with every feature on.
//! A text scan, like the rest of the judge: a test in a file no root reaches, under a
//! `#[cfg(any())]` module or behind a file-level `#![cfg(...)]` that cannot hold, is not kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::source::{self, Masked};

/// Every compiled `.rs` file of the crate in `dir` (canonical paths: a `#[path]` may reach into
/// another crate's folder), mapped to its source with the bodies of
/// switched-off inline modules blanked (newlines kept).
pub fn live_files(dir: &Path) -> BTreeMap<PathBuf, String> {
    let dir = &dir.canonicalize().expect("a member folder");
    let manifest: toml::Table = source::read(&dir.join("Cargo.toml")).parse().expect("member Cargo.toml");
    let features = features(&manifest);
    let mut queue: Vec<PathBuf> = roots(dir, &manifest);
    let mut out = BTreeMap::new();
    while let Some(file) = queue.pop() {
        let Ok(file) = file.canonicalize() else { continue };
        if out.contains_key(&file) || !file.is_file() {
            continue;
        }
        let src = source::read(&file);
        let m = source::mask(&src);
        if inner_cfg_off(&m, 0, &features) {
            continue;
        }
        let mut blanks = Vec::new();
        let module_dir = module_dir(&file, is_mod_rs(&file, dir));
        let file_dir = file.parent().unwrap_or(dir).to_path_buf();
        scan(&m, (0, m.code.len()), (&module_dir, &file_dir), &features, &mut queue, &mut blanks);
        out.insert(file, blank(&src, &blanks));
    }
    out
}

/// The crate's roots: the default target files and the paths its manifest names.
fn roots(dir: &Path, manifest: &toml::Table) -> Vec<PathBuf> {
    let mut out = vec![dir.join("src/lib.rs"), dir.join("src/main.rs")];
    for folder in ["src/bin", "tests", "benches", "examples"] {
        let Ok(entries) = std::fs::read_dir(dir.join(folder)) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            } else if p.join("main.rs").is_file() {
                out.push(p.join("main.rs"));
            }
        }
    }
    let lib = manifest.get("lib").and_then(|l| l.get("path")).and_then(|p| p.as_str());
    out.extend(lib.map(|p| dir.join(p)));
    for array in ["bin", "test", "bench", "example"] {
        let items = manifest.get(array).and_then(|v| v.as_array()).into_iter().flatten();
        out.extend(items.filter_map(|i| i.get("path").and_then(|p| p.as_str())).map(|p| dir.join(p)));
    }
    out
}

/// The crate's features, its optional dependencies included: all on, as `--all-features` builds.
fn features(manifest: &toml::Table) -> BTreeSet<String> {
    let mut out: BTreeSet<String> =
        manifest.get("features").and_then(|f| f.as_table()).into_iter().flatten().map(|(k, _)| k.clone()).collect();
    for deps in ["dependencies", "dev-dependencies"] {
        let table = manifest.get(deps).and_then(|d| d.as_table()).into_iter().flatten();
        out.extend(table.filter(|(_, v)| v.get("optional").and_then(toml::Value::as_bool) == Some(true)).map(|(k, _)| k.clone()));
    }
    out
}

/// A crate root, a `mod.rs`, or a root of `tests/`, `src/bin/`...: its modules sit beside it.
fn is_mod_rs(file: &Path, dir: &Path) -> bool {
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let parent = file.parent().unwrap_or(dir);
    let top = ["src/bin", "tests", "benches", "examples"].iter().any(|f| parent == dir.join(f));
    matches!(name, "lib.rs" | "main.rs" | "mod.rs") || top
}

fn module_dir(file: &Path, mod_rs: bool) -> PathBuf {
    let parent = file.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
    if mod_rs { parent } else { parent.join(file.file_stem().unwrap_or_default()) }
}

/// Walks the `mod` items of `range`: a file module is queued, an inline one is walked, and either
/// is dropped (an inline one blanked) when its `cfg` cannot hold.
/// `dirs` is the folder of the modules declared here and the one a `#[path]` is relative to.
fn scan(
    m: &Masked,
    range: (usize, usize),
    dirs: (&Path, &Path),
    feats: &BTreeSet<String>,
    queue: &mut Vec<PathBuf>,
    blanks: &mut Vec<(usize, usize)>,
) {
    let (dir, path_dir) = dirs;
    let mut from = range.0;
    while let Some(p) = source::find_word(&m.code[from..range.1], "mod") {
        let at = from + p;
        from = at + 3;
        let rest = &m.code[from..range.1];
        let name: String = rest.trim_start().chars().take_while(|&c| c.is_alphanumeric() || c == '_').collect();
        let after = rest.trim_start()[name.len()..].trim_start();
        if name.is_empty() {
            continue;
        }
        let start = source::attributes_before(&m.code, item_start(&m.code, at));
        let attrs = &m.text[start..at];
        let off = cfgs(attrs, "#[cfg(").iter().any(|c| holds(c, feats) == Some(false));
        if after.starts_with(';') {
            if !off {
                queue.extend(module_files(dir, path_dir, &name, path_attr(attrs)));
            }
        } else if after.starts_with('{') {
            let open = range.1 - after.len();
            let Some(close) = source::closing_brace(&m.code, open) else { return };
            if off || inner_cfg_off(m, open + 1, feats) {
                blanks.push((start, close + 1));
            } else {
                let inner = dir.join(&name);
                scan(m, (open + 1, close), (&inner, &inner), feats, queue, blanks);
            }
            from = close + 1;
        }
    }
}

/// The start of the item whose keyword is at `at`, before its `pub`, `pub(crate)`...
fn item_start(code: &str, at: usize) -> usize {
    let mut before = code[..at].trim_end();
    if before.ends_with(')')
        && let Some(open) = before.rfind('(')
        && before[..open].trim_end().ends_with("pub")
    {
        before = before[..open].trim_end();
    }
    match before.strip_suffix("pub") {
        Some(b) if !b.ends_with(|c: char| c.is_alphanumeric() || c == '_') => b.len(),
        _ => at,
    }
}

fn module_files(dir: &Path, path_dir: &Path, name: &str, path: Option<String>) -> Vec<PathBuf> {
    match path {
        Some(p) => vec![path_dir.join(p)],
        None => vec![dir.join(format!("{name}.rs")), dir.join(name).join("mod.rs")],
    }
}

/// The value of a `#[path = "..."]` among `attrs`.
fn path_attr(attrs: &str) -> Option<String> {
    let at = attrs.find("#[path")?;
    let rest = &attrs[at..];
    let open = rest.find('"')?;
    let close = open + 1 + rest[open + 1..].find('"')?;
    Some(rest[open + 1..close].to_string())
}

/// Whether the inner attributes that open the body at `from` hold a `cfg` that cannot hold.
fn inner_cfg_off(m: &Masked, from: usize, feats: &BTreeSet<String>) -> bool {
    let mut at = from;
    loop {
        let skipped = m.code[at..].len() - m.code[at..].trim_start().len();
        at += skipped;
        if !m.code[at..].starts_with("#![") {
            return false;
        }
        let Some(end) = attr_end(&m.code, at + 2) else { return false };
        if cfgs(&m.text[at..=end], "#![cfg(").iter().any(|c| holds(c, feats) == Some(false)) {
            return true;
        }
        at = end + 1;
    }
}

/// The `]` that closes the `[` at `open`.
fn attr_end(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, c) in code.bytes().enumerate().skip(open) {
        match c {
            b'[' => depth += 1,
            b']' if depth == 1 => return Some(k),
            b']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The predicates of every `cfg` attribute opening with `head` in `attrs`.
fn cfgs(attrs: &str, head: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = attrs[from..].find(head) {
        let open = from + p + head.len() - 1;
        let mut depth = 0usize;
        let close = attrs.bytes().enumerate().skip(open).find_map(|(k, c)| {
            match c {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(k)
        });
        let Some(close) = close else { break };
        out.push(attrs[open + 1..close].to_string());
        from = close;
    }
    out
}

/// A `cfg` predicate in a test build with every feature on: true, false, or not known here (an
/// option of the target or the profile, such as `debug_assertions` or `target_os`).
pub fn holds(pred: &str, feats: &BTreeSet<String>) -> Option<bool> {
    let pred = pred.trim();
    let call = |name: &str| pred.strip_prefix(name).map(str::trim_start).and_then(|r| r.strip_prefix('(')?.strip_suffix(')'));
    if let Some(args) = call("any") {
        let v: Vec<Option<bool>> = split_args(args).iter().map(|a| holds(a, feats)).collect();
        return if v.contains(&Some(true)) {
            Some(true)
        } else if v.iter().all(|x| *x == Some(false)) {
            Some(false)
        } else {
            None
        };
    }
    if let Some(args) = call("all") {
        let v: Vec<Option<bool>> = split_args(args).iter().map(|a| holds(a, feats)).collect();
        return if v.contains(&Some(false)) {
            Some(false)
        } else if v.iter().all(|x| *x == Some(true)) {
            Some(true)
        } else {
            None
        };
    }
    if let Some(arg) = call("not") {
        return holds(arg, feats).map(|b| !b);
    }
    if let Some((key, value)) = pred.split_once('=') {
        let (key, value) = (key.trim(), value.trim().trim_matches('"'));
        return match key {
            "feature" => Some(feats.contains(value)),
            k if k.starts_with("target_") || k == "panic" => None,
            _ => Some(false),
        };
    }
    match pred {
        "test" => Some(true),
        "debug_assertions" | "unix" | "windows" | "overflow_checks" => None,
        _ => Some(false),
    }
}

/// The top-level, comma-separated arguments of a `cfg` call.
fn split_args(args: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0usize, 0);
    for (k, c) in args.bytes().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&args[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    out.push(&args[start..]);
    out.into_iter().filter(|a| !a.trim().is_empty()).collect()
}

/// `src` with every range blanked, newlines kept.
fn blank(src: &str, ranges: &[(usize, usize)]) -> String {
    let mut b = src.as_bytes().to_vec();
    for &(from, to) in ranges {
        for c in &mut b[from..to] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    }
    String::from_utf8_lossy(&b).into_owned()
}

#[test]
fn switched_off_modules_and_dropped_files_are_not_reached() {
    let dir = std::env::temp_dir().join(format!("alpheus-arch-reach-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("Cargo.toml", "[package]\nname = \"x\"\n[features]\nfake = []\n");
    write(
        "src/lib.rs",
        "pub mod a;\n#[cfg(any())]\nmod gone;\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn kept() {}\n}\n\
         #[cfg(any())]\nmod tests_off {\n    #[test]\n    fn off() {}\n}\n#[cfg(feature = \"fake\")]\nmod f;\n",
    );
    write("src/a.rs", "#[cfg(test)]\nmod tests;\n");
    write("src/a/tests.rs", "#[test]\nfn deep() {}\n");
    write("src/gone.rs", "#[test]\nfn gone() {}\n");
    write("src/f.rs", "#[test]\nfn fake() {}\n");
    write("src/orphan.rs", "#[test]\nfn orphan() {}\n");
    write("tests/whole.rs", "#![cfg(any(test, feature = \"none\"))]\n#[path = \"support/s.rs\"]\nmod s;\n");
    write("tests/support/s.rs", "#[test]\nfn shared() {}\n");
    write("tests/off.rs", "#![cfg(feature = \"none\")]\n#[test]\nfn off_file() {}\n");
    let live = live_files(&dir);
    let names: BTreeSet<String> = live.values().flat_map(|s| source::tests_in(s)).map(|t| t.name).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    let want: BTreeSet<String> = ["kept", "deep", "fake", "shared"].iter().map(|s| s.to_string()).collect();
    assert_eq!(names, want);
    let none = BTreeSet::new();
    assert_eq!(holds("not(test)", &none), Some(false));
    assert_eq!(holds("any(test, debug_assertions)", &none), Some(true));
    assert_eq!(holds("not(debug_assertions)", &none), None);
    assert_eq!(holds("target_env = \"gnu\"", &none), None);
}
