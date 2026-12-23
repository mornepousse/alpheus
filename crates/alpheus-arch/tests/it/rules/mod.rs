//! The rule rows (harness §4): `rules.toml` holds one row per implicit rule of the inventories,
//! pinned by real tests or `missing` with an expiry that comes before the wave that moves its code.

mod pinned;
mod text;

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::source::{self, arch, members, read, root};

/// Where a `#[test]` function is: its path from the root, and whether it is `#[ignore]`d.
#[derive(Debug, Clone)]
pub struct Located {
    pub path: String,
    pub ignored: bool,
}

pub type Index = BTreeMap<String, Vec<Located>>;

/// Every `#[test]` function of the workspace members, this crate's included, by name.
pub fn test_index() -> Index {
    let root = root();
    let mut index = Index::new();
    let dirs = members(&root).into_iter().map(|(_, d)| d).chain([arch()]);
    for dir in dirs {
        for p in source::rust_files(&dir) {
            let path = p.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
            for t in source::tests_in(&read(&p)) {
                index.entry(t.name).or_default().push(Located { path: path.clone(), ignored: t.ignored });
            }
        }
    }
    index
}

/// The suites `tests/ignored.sh` runs with `--include-ignored`: (crate folder, target, name filter).
pub fn ignored_suites(script: &str) -> Vec<(String, String, String)> {
    let table = script.split("<<'TABLE'\n").nth(1).and_then(|t| t.split("\nTABLE").next()).unwrap_or("");
    table
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.len() == 6).then(|| (f[0].to_string(), f[1].to_string(), f[5].to_string()))
        })
        .collect()
}

/// An `#[ignore]`d test counts as a pin only in a suite the runner runs with `--include-ignored`.
fn runs_ignored(at: &Located, name: &str, suites: &[(String, String, String)]) -> bool {
    let parts: Vec<&str> = at.path.split('/').collect();
    let (Some(krate), Some(kind)) = (parts.get(1), parts.get(2)) else { return false };
    let target = match *kind {
        "tests" => parts.get(3).map(|t| t.trim_end_matches(".rs")).unwrap_or(""),
        _ => "lib",
    };
    suites.iter().any(|(c, t, filter)| c == krate && t == target && (filter == "-" || name.contains(filter.as_str())))
}

#[derive(Debug, Deserialize)]
pub struct Rule {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub pins: Vec<String>,
    #[serde(default)]
    pub missing: Vec<String>,
    pub until: Option<String>,
    pub moves: Option<String>,
    pub why: Option<String>,
    pub skip: Option<String>,
}

#[derive(Deserialize)]
struct RulesFile {
    rule: Vec<Rule>,
}

pub fn rules() -> Vec<Rule> {
    let file: RulesFile = toml::from_str(&read(&arch().join("rules.toml"))).expect("rules.toml");
    file.rule
}

/// The waves in order: `0` (the harness), then `A` to `F`.
pub fn rank(wave: &str) -> Option<usize> {
    ["0", "A", "B", "C", "D", "E", "F"].iter().position(|w| *w == wave)
}

pub fn step() -> String {
    read(&arch().join("step.txt")).trim().to_string()
}

/// What is wrong with one pin: no `#[test]` of that name, or only ignored ones nobody runs.
pub fn pin_fault(pin: &str, index: &Index, suites: &[(String, String, String)]) -> Option<String> {
    if let Some(path) = pin.strip_prefix("suite:") {
        let tests = root().join(path).is_file().then(|| source::tests_in(&read(&root().join(path))));
        return match tests {
            Some(t) if t.iter().any(|t| !t.ignored || runs_ignored(&Located { path: path.into(), ignored: true }, &t.name, suites)) => None,
            _ => Some(format!("{pin}: not a file holding a test that runs")),
        };
    }
    let Some((path, name)) = pin.strip_prefix("test:").and_then(|p| p.rsplit_once("::")) else {
        return Some(format!("{pin}: neither `test:<path>::<name>` nor `suite:<path>`"));
    };
    let Some(found) = index.get(name) else { return Some(format!("{pin}: no #[test] fn {name} in the workspace")) };
    let here: Vec<&Located> = found.iter().filter(|l| l.path == path).collect();
    if here.is_empty() {
        return Some(format!("{pin}: no #[test] fn {name} in {path}"));
    }
    let runs = here.iter().any(|l| !l.ignored || runs_ignored(l, name, suites));
    (!runs).then(|| format!("{pin}: ignored and in no suite of tests/ignored.sh"))
}

/// What is wrong with a row's shape: no pin, gap or skip; a gap without its expiry; an expiry
/// not before the move; a gap that a test of that name now fills.
pub fn row_faults(rule: &Rule, index: &Index) -> Vec<String> {
    let id = &rule.id;
    let mut out = Vec::new();
    if rule.text.is_empty() || (rule.pins.is_empty() && rule.missing.is_empty() && rule.skip.is_none()) {
        out.push(format!("{id}: a row needs a text and a pin, a gap or a skip"));
    }
    if rule.missing.is_empty() {
        return out;
    }
    let (until, moves) = (rule.until.as_deref().and_then(rank), rule.moves.as_deref().and_then(rank));
    match (until, moves, &rule.why) {
        (Some(u), Some(m), Some(_)) if u < m => {}
        (Some(_), Some(_), Some(_)) => out.push(format!("{id}: until must come before moves (until < move step)")),
        _ => out.push(format!("{id}: a missing row needs until, moves and why")),
    }
    out.extend(rule.missing.iter().filter(|m| index.contains_key(*m)).map(|m| format!("{id}: `{m}` exists now: pin it")));
    out
}

/// A gap due before the current step.
pub fn overdue(rule: &Rule, step: &str) -> Option<String> {
    let (until, now) = (rule.until.as_deref().and_then(rank)?, rank(step)?);
    (!rule.missing.is_empty() && until < now)
        .then(|| format!("{}: missing until {} but the step is {step}", rule.id, rule.until.as_deref().unwrap_or("")))
}

/// The wave of the split that made each crate; `0` for the crates that were there before it. A new
/// crate has no row and fails `the_step_is_not_behind_the_crates` until it is given its wave.
const MADE_IN: &[(&str, &[&str])] = &[
    (
        "0",
        &[
            "alpheus",
            "alpheus-card",
            "alpheus-center",
            "alpheus-common",
            "alpheus-daemon",
            "alpheus-keyring-prompt",
            "alpheus-launch",
            "alpheus-lock",
            "alpheus-paint",
            "alpheus-pinentry",
            "alpheus-polkit",
            "alpheus-polkit-prompt",
            "alpheus-surface",
            "alpheus-wifi-qr",
        ],
    ),
    ("A", &["alpheus-base", "alpheus-config", "alpheus-vocab"]),
    ("B", &["alpheus-compositor", "alpheus-sources", "alpheus-sources-dbus", "alpheus-session-bus", "alpheus-bar"]),
    ("C", &["alpheus-displays", "alpheus-popups", "alpheus-status"]),
    ("D", &["alpheus-timer", "alpheus-notify", "alpheus-shield", "alpheus-quick"]),
    ("E", &["alpheus-captures", "alpheus-notes", "alpheus-settings"]),
    ("F", &["alpheus-launcher-kit", "alpheus-launcher"]),
];

/// What is wrong between `step` and the crates that exist: a crate of no wave, or a crate of a wave
/// the step has not reached (its wave started and `step.txt` was not moved, so no gap could expire).
pub fn step_faults(step: &str, crates: &[String], made_in: &[(&str, &[&str])]) -> Vec<String> {
    let now = rank(step);
    let wave = |name: &str| made_in.iter().find(|(_, list)| list.contains(&name)).map(|(w, _)| *w);
    crates
        .iter()
        .filter_map(|c| match wave(c) {
            None => Some(format!("{c}: no wave in MADE_IN")),
            Some(w) if rank(w) > now => Some(format!("{c} is wave {w}'s but the step is {step}")),
            Some(_) => None,
        })
        .collect()
}

/// `step.txt` follows the code: once a wave's crate is in the workspace, the step is at least that
/// wave. Read from the members, not from the `split/post-*` tags: a pushed branch, a worktree of
/// another clone and a Nix build carry the crates and not the tags.
#[test]
fn the_step_is_not_behind_the_crates() {
    let crates: Vec<String> = members(&root()).into_iter().map(|(name, _)| name).collect();
    assert!(crates.len() >= 20, "the members were not read");
    assert_eq!(step_faults(&step(), &crates, MADE_IN), Vec::<String>::new());
}

#[test]
fn every_pin_exists() {
    let (index, suites) = (test_index(), ignored_suites(&read(&root().join("tests/ignored.sh"))));
    assert!(!suites.is_empty(), "tests/ignored.sh's table was not read");
    let faults: Vec<String> = rules().iter().flat_map(|r| r.pins.iter()).filter_map(|p| pin_fault(p, &index, &suites)).collect();
    assert_eq!(faults, Vec::<String>::new());
}

#[test]
fn every_row_is_well_formed() {
    let (rules, index) = (rules(), test_index());
    let mut faults: Vec<String> = rules.iter().flat_map(|r| row_faults(r, &index)).collect();
    let mut ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    let before = ids.len();
    ids.dedup();
    if ids.len() != before {
        faults.push("two rows share an id".into());
    }
    assert_eq!(faults, Vec::<String>::new());
}

#[test]
fn no_gap_outlives_its_step() {
    let step = step();
    assert!(rank(&step).is_some(), "step.txt holds a wave (0, A .. F), not `{step}`");
    let faults: Vec<String> = rules().iter().filter_map(|r| overdue(r, &step)).collect();
    assert_eq!(faults, Vec::<String>::new());
}

#[test]
fn gap_report() {
    let rules = rules();
    let skipped = rules.iter().filter(|r| r.skip.is_some()).count();
    let missing = rules.iter().filter(|r| r.skip.is_none() && !r.missing.is_empty()).count();
    let pinned = rules.len() - skipped - missing;
    println!("{pinned} pinned, {missing} missing, {skipped} skipped (step {})", step());
}

#[test]
fn the_rule_checks_bite() {
    // A pin on a helper `fn`, on a name in a comment, and on an ignored test nobody runs.
    let mut index = Index::new();
    for t in source::tests_in("fn helper() {}\n// #[test] fn ghost() {}\n#[test]\nfn real() {}\n#[test]\n#[ignore]\nfn off() {}") {
        index.entry(t.name).or_default().push(Located { path: "crates/x/src/a.rs".into(), ignored: t.ignored });
    }
    let suites = ignored_suites("table() {\n\tcat <<'TABLE'\nx heavy debug - - -\nTABLE\n}");
    assert_eq!(suites, [("x".into(), "heavy".into(), "-".into())]);
    assert!(pin_fault("test:crates/x/src/a.rs::real", &index, &suites).is_none());
    for bad in [
        "test:crates/x/src/a.rs::helper",
        "test:crates/x/src/a.rs::ghost",
        "test:crates/x/src/a.rs::off",
        "real",
        "test:crates/x/src/b.rs::real",
    ] {
        assert!(pin_fault(bad, &index, &suites).is_some(), "{bad}");
    }
    let heavy = Located { path: "crates/x/tests/heavy/main.rs".into(), ignored: true };
    assert!(runs_ignored(&heavy, "off", &suites));
    // A gap whose expiry is not before its move, one without a reason, and one overdue.
    let gap = |until: &str, moves: &str, why: Option<&str>| Rule {
        id: "R-x".into(),
        text: "t".into(),
        pins: vec![],
        missing: vec!["to_write".into()],
        until: Some(until.into()),
        moves: Some(moves.into()),
        why: why.map(String::from),
        skip: None,
    };
    assert!(row_faults(&gap("0", "A", Some("w")), &index).is_empty());
    assert_eq!(row_faults(&gap("B", "B", Some("w")), &index).len(), 1);
    assert_eq!(row_faults(&gap("0", "A", None), &index).len(), 1);
    assert!(overdue(&gap("0", "A", Some("w")), "0").is_none());
    assert!(overdue(&gap("0", "A", Some("w")), "A").is_some());
    // A step left behind a wave's crate, and a crate nobody gave a wave.
    let made: &[(&str, &[&str])] = &[("0", &["old"]), ("B", &["new"])];
    let crates = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(step_faults("B", &crates(&["old", "new"]), made).is_empty());
    assert!(step_faults("0", &crates(&["old"]), made).is_empty());
    assert_eq!(step_faults("A", &crates(&["old", "new"]), made), ["new is wave B's but the step is A"]);
    assert_eq!(step_faults("F", &crates(&["stray"]), made), ["stray: no wave in MADE_IN"]);
    assert_eq!(step_faults("nonsense", &crates(&["new"]), made).len(), 1, "an unreadable step is behind everything");
}
