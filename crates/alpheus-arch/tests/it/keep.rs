//! The tripwires on the test set itself (agent-rules §3.3): every base test is kept by content,
//! every test binary lists at least its base count, and the test-shaping keys of every
//! `Cargo.toml` are those recorded in `base-tests.txt`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::reach;
use crate::source::{self, arch, members, read, root};

/// One `#[test]` of the tree: crate, file in the crate, name, and its normalised text's hashes
/// (the first as written, the others after a rewrite map is undone).
pub struct Kept {
    pub krate: String,
    pub file: String,
    pub name: String,
    pub hashes: Vec<String>,
}

/// One `old => new` pair of a map, and the test files it is undone in: those whose path from the
/// repository's root starts with one of `scope`'s prefixes; every file when `scope` is empty.
pub struct Rewrite {
    scope: Vec<String>,
    old: String,
    new: String,
}

impl Rewrite {
    fn reads(&self, file: &str) -> bool {
        self.scope.is_empty() || self.scope.iter().any(|prefix| file.starts_with(prefix.as_str()))
    }
}

/// The pairs of one map's text. A line `[prefix prefix ...]` scopes the pairs under it, down to
/// the next such line or the map's end; `[]` ends a scope. A line without `=>` is a comment.
pub fn pairs_of(map: &str) -> Vec<Rewrite> {
    let (mut scope, mut out) = (Vec::new(), Vec::new());
    for line in map.lines() {
        let header = line.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')).filter(|_| !line.contains("=>"));
        if let Some(prefixes) = header {
            scope = prefixes.split_whitespace().map(str::to_string).collect();
        } else if let Some((old, new)) = line.split_once("=>") {
            out.push(Rewrite { scope: scope.clone(), old: source::normalise(old), new: source::normalise(new) });
        }
    }
    out
}

/// `old => new` lines of `rewrites/*.map`: the paths a move script rewrote (`wave-*.map`) and the
/// reviewed hand edits of a base test's body, each with its reason (`judge-edits.map`). None exist
/// before wave A. A pair whose new side is a path any crate may write (`crate::model::`) is scoped
/// to the crate it was written for: undone everywhere, it would also rewrite a later crate's tests.
fn rewrites() -> Vec<Rewrite> {
    let Ok(dir) = std::fs::read_dir(arch().join("rewrites")) else { return Vec::new() };
    let mut maps: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "map")).collect();
    maps.sort();
    maps.iter().flat_map(|p| pairs_of(&read(p))).collect()
}

/// A test body with the pairs that read `file` undone, in the maps' order.
fn undone(body: &str, file: &str, maps: &[Rewrite]) -> String {
    maps.iter().filter(|m| m.reads(file)).fold(body.to_string(), |b, m| b.replace(m.new.as_str(), &m.old))
}

/// The tests of every workspace member that cargo compiles: in a file reached from a crate root
/// through `mod` declarations, under no `cfg` that cannot hold (`reach`).
pub fn head_tests() -> Vec<Kept> {
    let (root, maps) = (root(), rewrites());
    let mut out = Vec::new();
    for (krate, dir) in members(&root) {
        for (p, live) in reach::live_files(&dir) {
            let file = match p.strip_prefix(&dir) {
                Ok(rel) => rel.to_string_lossy().into_owned(),
                Err(_) => format!("../{}", p.strip_prefix(root.join("crates")).unwrap_or(&p).display()),
            };
            let from_root = p.strip_prefix(&root).unwrap_or(&p).to_string_lossy().into_owned();
            for t in source::tests_in(&live) {
                let mut hashes = vec![source::hash(&t.body)];
                hashes.push(source::hash(&undone(&t.body, &from_root, &maps)));
                hashes.dedup();
                out.push(Kept { krate: krate.clone(), file: file.clone(), name: t.name, hashes });
            }
        }
    }
    out
}

/// The `test` lines of `base-tests.txt`.
pub fn base_lines(kind: &str) -> Vec<Vec<String>> {
    let text = read(&arch().join("base-tests.txt"));
    text.lines().filter(|l| l.starts_with(&format!("{kind}\t"))).map(|l| l.split('\t').skip(1).map(str::to_string).collect()).collect()
}

/// Base tests (crate, file, name, hash) with no test at HEAD of that name and text, as a multiset.
pub fn lost(base: &[Vec<String>], head: &[Kept]) -> Vec<String> {
    let mut have: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for k in head {
        for h in &k.hashes {
            *have.entry((k.name.as_str(), h.as_str())).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for b in base {
        let slot = have.entry((b[2].as_str(), b[3].as_str())).or_default();
        match slot.checked_sub(1) {
            Some(left) => *slot = left,
            None => out.push(format!("{}/{}: `{}` was removed, weakened or ignored", b[0], b[1], b[2])),
        }
    }
    out
}

#[test]
fn tests_are_kept() {
    let base = base_lines("test");
    assert!(base.len() > 5000, "base-tests.txt was not read: {}", base.len());
    let gone = lost(&base, &head_tests());
    println!("base tests found: {} of {}", base.len() - gone.len(), base.len());
    assert_eq!(gone, Vec::<String>::new(), "a base test's body changes only in a judge commit");
}

/// The test-shaping keys of one manifest (agent-rules §1), one `key\tvalue` each.
fn shaping_keys(manifest: &toml::Table, is_root: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut take = |key: String, v: Option<&toml::Value>| {
        if let Some(v) = v {
            out.push((key, v.to_string()));
        }
    };
    let table = |name: &str| manifest.get(name).and_then(|v| v.as_table());
    for key in ["autotests", "autobenches", "autobins", "autoexamples", "autolib", "build"] {
        take(format!("package.{key}"), table("package").and_then(|p| p.get(key)));
    }
    for key in ["test", "doctest", "harness", "path", "crate-type"] {
        take(format!("lib.{key}"), table("lib").and_then(|l| l.get(key)));
    }
    for array in ["bin", "test", "bench", "example"] {
        for (k, item) in manifest.get(array).and_then(|v| v.as_array()).into_iter().flatten().enumerate() {
            take(format!("{array}[{k}]"), Some(item));
        }
    }
    take("features".into(), manifest.get("features"));
    if is_root {
        let workspace = table("workspace");
        for key in ["members", "exclude", "default-members", "lints"] {
            take(format!("workspace.{key}"), workspace.and_then(|w| w.get(key)));
        }
        take("profile".into(), manifest.get("profile"));
    }
    out
}

/// Every manifest's shaping keys, and every `build.rs`, `.cargo/config.toml` (or `.cargo/config`)
/// and `rust-toolchain*` beside one: `path\tkey\tvalue` lines.
pub fn toml_lines(root: &Path) -> BTreeSet<String> {
    let mut manifests = vec![root.join("Cargo.toml")];
    let crates = std::fs::read_dir(root.join("crates")).expect("crates/");
    let mut dirs: Vec<PathBuf> = crates.flatten().map(|e| e.path()).filter(|p| p.join("Cargo.toml").is_file()).collect();
    dirs.sort();
    manifests.extend(dirs.iter().map(|d| d.join("Cargo.toml")));
    let mut out = BTreeSet::new();
    for m in &manifests {
        let rel = m.strip_prefix(root).unwrap().to_string_lossy().into_owned();
        let table: toml::Table = read(m).parse().unwrap_or_else(|e| panic!("{rel}: {e}"));
        for (k, v) in shaping_keys(&table, m == &manifests[0]) {
            out.insert(format!("{rel}\t{k}\t{v}"));
        }
        for file in ["build.rs", ".cargo/config.toml", ".cargo/config", "rust-toolchain", "rust-toolchain.toml"] {
            if m.with_file_name(file).is_file() {
                out.insert(format!("{rel}\t{file}\tpresent"));
            }
        }
    }
    out
}

#[test]
fn cargo_tomls_are_judged() {
    let base: BTreeSet<String> = base_lines("toml").iter().map(|f| f.join("\t")).collect();
    assert!(!base.is_empty(), "base-tests.txt holds no toml lines");
    let head = toml_lines(&root());
    let mut faults: Vec<String> = head.difference(&base).map(|l| format!("new or changed: {l}")).collect();
    faults.extend(base.difference(&head).map(|l| format!("gone or changed: {l}")));
    assert_eq!(faults, Vec::<String>::new(), "a test-shaping key changes only in a judge commit");
}

/// Per test binary (`<package> <kind>:<target>`), how many tests `--list` shows, and how many of
/// them are ignored. Every feature on, so the binaries behind one (`fake-auth`) are counted. Builds the workspace's tests in `ALPHEUS_ARCH_TARGET` (default
/// `target/arch-list`), never in the target directory of the `cargo test` that runs this.
pub fn listed_counts() -> BTreeMap<String, (usize, usize)> {
    let root = root();
    let target = std::env::var_os("ALPHEUS_ARCH_TARGET").map_or_else(|| root.join("target/arch-list"), PathBuf::from);
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let build = Command::new(cargo)
        .args(["test", "--workspace", "--exclude", "alpheus-arch", "--all-features", "--no-run", "--offline", "--message-format=json"])
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(&root)
        .output()
        .expect("cargo test --no-run");
    assert!(build.status.success(), "the workspace's tests did not build");
    // A cleared environment and an empty temporary folder: should a program ever slip through the
    // filter of `executables`, it reaches no session, bus or display.
    let scratch = std::env::temp_dir().join(format!("alpheus-arch-list-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let mut out = BTreeMap::new();
    for (key, exe) in executables(&String::from_utf8_lossy(&build.stdout)) {
        let count = |extra: &[&str]| {
            let mut list = Command::new(&exe);
            list.env_clear().env("HOME", &scratch).env("XDG_RUNTIME_DIR", &scratch).current_dir(&scratch);
            let o = list.arg("--list").args(extra).stdin(std::process::Stdio::null()).output().expect("--list");
            String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.ends_with(": test")).count()
        };
        out.insert(key, (count(&[]), count(&["--ignored"])));
    }
    std::fs::remove_dir_all(&scratch).unwrap();
    out
}

/// `(binary key, executable)` of every test artifact of `cargo --message-format=json` output. Only
/// `profile.test` artifacts: a program built for the integration tests is the real program, and
/// `--list` is not its flag.
pub fn executables(json: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in json.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let (Some(exe), Some(id), Some(true)) = (v["executable"].as_str(), v["package_id"].as_str(), v["profile"]["test"].as_bool()) else {
            continue;
        };
        let fragment = id.rsplit('#').next().unwrap_or(id);
        let package = match fragment.split_once('@') {
            Some((name, _)) => name.to_string(),
            None => id.split('#').next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string(),
        };
        let kind = v["target"]["kind"][0].as_str().unwrap_or("?");
        out.push((format!("{package} {kind}:{}", v["target"]["name"].as_str().unwrap_or("?")), exe.to_string()));
    }
    out
}

/// Binaries that list fewer tests, or fewer that run, than at base; or that are gone.
pub fn shrunk(base: &[Vec<String>], head: &BTreeMap<String, (usize, usize)>) -> Vec<String> {
    let mut out = Vec::new();
    for b in base {
        let (listed, ignored): (usize, usize) = (b[1].parse().unwrap(), b[2].parse().unwrap());
        match head.get(&b[0]) {
            None => out.push(format!("{}: the binary is gone", b[0])),
            Some(&(l, i)) if l < listed || l - i < listed - ignored => {
                out.push(format!("{}: {l} listed ({i} ignored), base {listed} ({ignored})", b[0]));
            }
            Some(_) => {}
        }
    }
    out
}

/// The workspace's sum: every binary together lists at least base's sum plus the tests added
/// since (a test moved from a binary to a new one is still counted once).
pub fn sum_short(base: &[Vec<String>], head: &BTreeMap<String, (usize, usize)>, added: usize) -> Option<String> {
    let was: usize = base.iter().map(|b| b[1].parse::<usize>().unwrap()).sum();
    let now: usize = head.values().map(|&(l, _)| l).sum();
    (now < was + added).then(|| format!("the workspace lists {now} tests, base {was} plus {added} added"))
}

#[test]
#[ignore = "builds the workspace's tests in their own target directory (about two minutes)"]
fn test_counts_hold() {
    let base = base_lines("count");
    assert!(!base.is_empty(), "base-tests.txt holds no count lines");
    let head = listed_counts();
    assert_eq!(shrunk(&base, &head), Vec::<String>::new());
    let added = head_tests().len().saturating_sub(base_lines("test").len());
    assert_eq!(sum_short(&base, &head, added), None);
}

/// Writes `base-tests.txt` from the tree; only for the orchestrator (`ALPHEUS_ORCHESTRATOR=1`), once, on B0.
#[test]
#[ignore = "writes a judge file; orchestrator only"]
fn record_base_tests() {
    assert_eq!(std::env::var("ALPHEUS_ORCHESTRATOR").as_deref(), Ok("1"), "orchestrator only");
    let mut text = String::from("# The test set of B0 (a8a96781), alpheus-arch excluded; agent-rules §3.3.\n");
    text.push_str("# test\tcrate\tfile\tname\thash | count\tbinary\tlisted\tignored | toml\tmanifest\tkey\tvalue\n");
    text.push_str("# The members line includes alpheus-arch: the judge commit that adds it.\n");
    let mut tests: Vec<String> =
        head_tests().iter().map(|k| format!("test\t{}\t{}\t{}\t{}\n", k.krate, k.file, k.name, k.hashes[0])).collect();
    tests.sort();
    text.extend(tests);
    text.extend(listed_counts().iter().map(|(k, (l, i))| format!("count\t{k}\t{l}\t{i}\n")));
    text.extend(toml_lines(&root()).iter().map(|l| format!("toml\t{l}\n")));
    std::fs::write(arch().join("base-tests.txt"), text).unwrap();
}

#[test]
fn the_test_set_tripwires_bite() {
    let base_src = "#[test]\nfn a() { assert!(x()); }\n#[test]\nfn b() { assert!(y()); }\n";
    let base: Vec<Vec<String>> =
        source::tests_in(base_src).iter().map(|t| vec!["c".into(), "f.rs".into(), t.name.clone(), source::hash(&t.body)]).collect();
    let head = |src: &str| -> Vec<Kept> {
        let found = source::tests_in(src);
        found
            .iter()
            .map(|t| Kept { krate: "c".into(), file: "g.rs".into(), name: t.name.clone(), hashes: vec![source::hash(&t.body)] })
            .collect()
    };
    assert!(
        lost(&base, &head("// moved and reformatted\n#[test] fn b() {\n    assert!(y());\n}\n#[test] fn a() { assert!(x()); }")).is_empty()
    );
    assert_eq!(lost(&base, &head("#[test]\nfn a() { assert!(x()); }\n")).len(), 1, "a deleted test");
    assert_eq!(lost(&base, &head("#[test]\n#[ignore]\nfn a() { assert!(x()); }\n#[test]\nfn b() {}\n")).len(), 2, "ignored, emptied");
    let maps =
        pairs_of("a::x => b::x\n[crates/one/ crates/two/]\n# a comment\ncrate::old:: => crate::model::\n[]\n[\"f.rs\"] => [\"g.rs\"]\n");
    assert_eq!(
        maps.iter().map(|m| m.scope.len()).collect::<Vec<_>>(),
        [0, 2, 0],
        "a scope holds to the next header; a pair that opens with a bracket is a pair"
    );
    let body = "b::x(crate::model::y,[\"g.rs\"])";
    assert_eq!(undone(body, "crates/two/src/t.rs", &maps), "a::x(crate::old::y,[\"f.rs\"])");
    assert_eq!(
        undone(body, "crates/three/src/t.rs", &maps),
        "a::x(crate::model::y,[\"f.rs\"])",
        "a scoped pair is not undone in another crate's test"
    );
    let counts = vec![vec!["p test:t".to_string(), "10".into(), "2".into()], vec!["p lib:p".to_string(), "3".into(), "0".into()]];
    let head_counts: BTreeMap<String, (usize, usize)> = [("p test:t".to_string(), (10, 3))].into();
    assert_eq!(shrunk(&counts, &head_counts).len(), 2, "one more ignored, one binary gone");
    let grown: BTreeMap<String, (usize, usize)> = [("p test:t".to_string(), (10, 2)), ("p lib:p".to_string(), (3, 0))].into();
    assert_eq!(sum_short(&counts, &grown, 0), None);
    assert!(sum_short(&counts, &grown, 1).is_some(), "a test added in the text that no binary lists");
    let json = r#"{"reason":"compiler-artifact","package_id":"path+file:///w/crates/alpheus-x#0.4.11","target":{"kind":["test"],"name":"memory"},"profile":{"test":true},"executable":"/t/memory-1"}"#;
    assert_eq!(executables(json), [("alpheus-x test:memory".to_string(), "/t/memory-1".to_string())]);
    let program = json.replace(r#""test":true"#, r#""test":false"#);
    assert!(executables(&program).is_empty(), "a program built for the tests is never run");
    let off: toml::Table = "[package]\nautotests = false\n[[test]]\nname = \"t\"\ntest = false\n".parse().unwrap();
    assert_eq!(shaping_keys(&off, false).len(), 2, "autotests and a [[test]] switched off are both read");
    let lib: toml::Table =
        "[package]\nautolib = false\n[lib]\npath = \"x.rs\"\ncrate-type = [\"cdylib\"]\n[[example]]\nname = \"e\"\n".parse().unwrap();
    assert_eq!(shaping_keys(&lib, false).len(), 4, "autolib, lib.path, lib.crate-type and an [[example]] are read");
}
