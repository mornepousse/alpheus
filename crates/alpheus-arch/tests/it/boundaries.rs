//! What the shell's programs carry, and what stays in the daemon across the whole workspace, read
//! from Cargo.lock: the daemon does not carry ratatui nor zbus, the launch client stays tiny,
//! D-Bus and the matcher do not spread.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::root;

/// Package → names of its direct dependencies, from Cargo.lock.
fn graph() -> BTreeMap<String, BTreeSet<String>> {
    let path = root().join("Cargo.lock");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let lock: toml::Table = toml::from_str(&text).expect("unreadable Cargo.lock");
    let mut g: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in lock["package"].as_array().expect("[[package]]") {
        let name = p["name"].as_str().expect("name").to_string();
        let deps: Vec<String> = p
            .get("dependencies")
            .and_then(|d| d.as_array())
            .map(|d| d.iter().filter_map(|x| x.as_str()).map(|s| s.split(' ').next().unwrap_or(s).to_string()).collect())
            .unwrap_or_default();
        g.entry(name).or_default().extend(deps);
    }
    g
}

/// Transitive closure of `root`'s dependencies (root excluded).
fn closure(g: &BTreeMap<String, BTreeSet<String>>, root: &str) -> BTreeSet<String> {
    assert!(g.contains_key(root), "{root} missing from Cargo.lock");
    let mut seen = BTreeSet::new();
    let mut stack = vec![root.to_string()];
    while let Some(p) = stack.pop() {
        for d in g.get(&p).into_iter().flatten() {
            if seen.insert(d.clone()) {
                stack.push(d.clone());
            }
        }
    }
    seen
}

#[test]
fn the_daemon_does_not_carry_ratatui() {
    let f = closure(&graph(), "alpheus-daemon");
    assert!(f.contains("alpheus-common"), "{f:?}");
    for forbidden in ["ratatui", "crossterm"] {
        assert!(!f.contains(forbidden), "the daemon pulls in {forbidden}");
    }
}

/// The workspace's crates, from the root `Cargo.toml`'s `[workspace] members` (the last component of
/// each path, which is the package's name): a new crate is covered by the boundary tests below
/// until it is listed as an exception, with its reason.
fn members() -> Vec<String> {
    let path = root().join("Cargo.toml");
    let root: toml::Table = toml::from_str(&std::fs::read_to_string(&path).unwrap()).expect("unreadable Cargo.toml");
    let list = root["workspace"]["members"].as_array().expect("[workspace] members");
    list.iter().map(|m| m.as_str().expect("a member path").rsplit('/').next().unwrap().to_string()).collect()
}

/// The crates that may carry `dbus` besides the daemon, each with the reason it does.
const EXCEPTIONS: &[(&str, &str)] = &[
    ("alpheus-sources-dbus", "the daemon's system bus readers, cut from it at wave B of the split: the daemon's own dbus, one layer down"),
    (
        "alpheus-session-bus",
        "the daemon's session bus connection, cut from it at wave B of the split: the daemon's own dbus, one layer down",
    ),
    ("alpheus-polkit", "the polkit agent owns one bus connection (it registers with polkit and answers its calls)"),
    ("alpheus-keyring-prompt", "gcr's prompter is started by D-Bus and serves its session-bus interface"),
    ("alpheus-guard-tests", "test-only: its fake gcr client, polkitd and private bus peers"),
];

/// The crates that may carry `nucleo-matcher` besides the daemon.
const NUCLEO_EXCEPTIONS: &[(&str, &str)] = &[(
    "alpheus-launcher",
    "the launcher's ranker moved there from the daemon with its matcher (wave F): the daemon carries it through this crate",
)];

/// Every workspace crate but the daemon, which holds `dep`, is free of it unless `exceptions` names it
/// (and then it really carries it: an exception that went stale is a failure too).
fn stays_in_the_daemon(dep: &str, exceptions: &[(&str, &str)]) {
    let g = graph();
    let members = members();
    assert!(closure(&g, "alpheus-daemon").contains(dep), "the daemon carries {dep}");
    for (name, reason) in exceptions {
        assert!(members.iter().any(|m| m == name) && closure(&g, name).contains(dep), "{name} is no exception ({reason})");
    }
    for p in members.iter().filter(|m| *m != "alpheus-daemon") {
        assert!(exceptions.iter().any(|(e, _)| e == p) || !closure(&g, p).contains(dep), "{p} pulls in {dep}");
    }
}

#[test]
fn dbus_stays_in_the_daemon() {
    stays_in_the_daemon("dbus", EXCEPTIONS);
    for p in members() {
        assert!(!closure(&graph(), &p).contains("dbus-crossroads"), "{p} pulls in dbus-crossroads");
    }
}

/// The names that must never come back into the daemon's tree: zbus and
/// its async stack, whose executor thread and `blocking`'s pool thread
/// (1.7 wakes every 500 ms forever) the move to dbus-rs removed. (libdbus
/// and libsystemd are system libraries, not crates: allowed.) `dbus-crossroads`
/// went with the watcher's hand dispatch: its return is a regression too.
const GONE: [&str; 5] = ["zbus", "blocking", "async-io", "async-executor", "dbus-crossroads"];

fn forbidden_in(deps: &BTreeSet<String>) -> Vec<&'static str> {
    GONE.into_iter().filter(|g| deps.contains(*g)).collect()
}

#[test]
fn neither_zbus_nor_blocking_is_in_the_daemon() {
    let found = forbidden_in(&closure(&graph(), "alpheus-daemon"));
    assert!(found.is_empty(), "back in alpheus-daemon's dependency tree: {found:?}");
}

#[test]
fn the_absence_check_bites_on_a_tree_with_zbus() {
    let tree: BTreeSet<String> = ["dbus", "zbus", "blocking", "dbus-crossroads"].map(String::from).into();
    assert_eq!(forbidden_in(&tree), ["zbus", "blocking", "dbus-crossroads"]);
}

#[test]
fn nucleo_stays_in_the_daemon() {
    stays_in_the_daemon("nucleo-matcher", NUCLEO_EXCEPTIONS);
}

/// `alpheus-launch` runs on every key press and in every script menu: std
/// alpheus-common and alpheus-ipc (the protocol it speaks) only — no Wayland,
/// no fonts, no TUI, no D-Bus, no matcher, no keyboard library.
#[test]
fn alpheus_launch_stays_tiny() {
    let g = graph();
    let direct: Vec<&str> = g["alpheus-launch"].iter().map(String::as_str).collect();
    assert_eq!(direct, ["alpheus-common", "alpheus-ipc"], "alpheus-launch's direct dependencies");
    let f = closure(&g, "alpheus-launch");
    for forbidden in [
        "wayland-client",
        "smithay-client-toolkit",
        "cosmic-text",
        "ratatui",
        "crossterm",
        "zbus",
        "dbus",
        "nucleo-matcher",
        "xkbcommon",
        "xkeysym",
    ] {
        assert!(!f.contains(forbidden), "alpheus-launch pulls in {forbidden}");
    }
}
