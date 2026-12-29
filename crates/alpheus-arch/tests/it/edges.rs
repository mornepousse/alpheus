//! The edge test (split-in-place §a.4): every workspace edge goes down a layer, a confined crate is
//! named only by its allowance, and every crate is classified. The tables are today's graph, before
//! any crate is cut; the orchestrator adds a crate's row in the commit that creates it.

use std::collections::BTreeSet;
use std::process::Command;

use crate::source::root;

/// L0 .. L6 of split-in-place §a.1.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Layer {
    Base,
    Config,
    Vocab,
    Source,
    Model,
    Leaf,
    Root,
}

/// Today's crates. `Leaf` holds wave C's: a leaf names the layers below and no other leaf.
/// The card and the control center's library are kits under their programs, so `Model`; so is the
/// launcher's kit (the sources it lists), beside `alpheus-bar` and below every leaf; the launcher's
/// pure half above it is a leaf.
const CRATES: &[(&str, Layer)] = &[
    ("alpheus-common", Layer::Base),
    ("alpheus-paint", Layer::Base),
    ("alpheus-surface", Layer::Base),
    ("alpheus-base", Layer::Base),
    ("alpheus-ipc", Layer::Base),
    ("alpheus-config", Layer::Config),
    ("alpheus-vocab", Layer::Vocab),
    ("alpheus-compositor", Layer::Source),
    ("alpheus-sources", Layer::Source),
    ("alpheus-sources-dbus", Layer::Source),
    ("alpheus-session-bus", Layer::Source),
    ("alpheus-bar", Layer::Model),
    ("alpheus-card", Layer::Model),
    ("alpheus-center", Layer::Model),
    ("alpheus-launcher-kit", Layer::Model),
    ("alpheus-polkit-request", Layer::Model),
    ("alpheus-displays", Layer::Leaf),
    ("alpheus-popups", Layer::Leaf),
    ("alpheus-status", Layer::Leaf),
    ("alpheus-timer", Layer::Leaf),
    ("alpheus-notify", Layer::Leaf),
    ("alpheus-shield", Layer::Leaf),
    ("alpheus-quick", Layer::Leaf),
    ("alpheus-captures", Layer::Leaf),
    ("alpheus-notes", Layer::Leaf),
    ("alpheus-settings", Layer::Leaf),
    ("alpheus-launcher", Layer::Leaf),
    ("alpheus", Layer::Root),
    ("alpheus-arch", Layer::Root),
    ("alpheus-daemon", Layer::Root),
    ("alpheus-guard-tests", Layer::Root),
    ("alpheus-keyring-prompt", Layer::Root),
    ("alpheus-launch", Layer::Root),
    ("alpheus-lock", Layer::Root),
    ("alpheus-pinentry", Layer::Root),
    ("alpheus-polkit", Layer::Root),
    ("alpheus-polkit-prompt", Layer::Root),
    ("alpheus-wifi-qr", Layer::Root),
];

/// The edges of today's graph that do not go down a layer: inside the base layer, a bus crate over
/// the readers' crate beside it (the orchestrator's decision at wave B: the bus crates may name
/// `alpheus-sources` and `alpheus-compositor`), the session bus over the system bus crate, which
/// holds the D-Bus plumbing both share (`dbusrs_bus`, the well-known names; the same orchestrator's
/// decision, one way only: `alpheus-sources-dbus` never names `alpheus-session-bus`), and the
/// end-to-end tests that run another program's own code: the daemon's over its bridge, the guard
/// group's over the keyring prompt's exchange. The list only shrinks: an edge that is gone fails
/// until its row is removed, and a new one has no row.
const ALLOWED: &[(&str, &str)] = &[
    ("alpheus-paint", "alpheus-common"),
    ("alpheus-surface", "alpheus-common"),
    ("alpheus-surface", "alpheus-base"),
    ("alpheus-surface", "alpheus-paint"),
    ("alpheus-base", "alpheus-common"),
    ("alpheus-ipc", "alpheus-common"),
    ("alpheus-ipc", "alpheus-base"),
    ("alpheus-sources-dbus", "alpheus-sources"),
    ("alpheus-session-bus", "alpheus-sources"),
    ("alpheus-session-bus", "alpheus-sources-dbus"),
    ("alpheus-guard-tests", "alpheus-keyring-prompt"),
    ("alpheus-daemon", "alpheus-launch"),
];

/// Crates that only some crates may name: today's allowances (`wayland-client` and `calloop` come
/// through the toolkit's re-exports and get no row, §a.4).
const CONFINED: &[(&str, &[&str])] = &[
    // In the daemon's family `dbus` is named by the two bus crates and the root alone
    // (`alpheus-sources-dbus`, `alpheus-session-bus`, and the daemon, whose features still read
    // messages). The keyring prompt and the polkit agent are programs of their own, each on its
    // own bus connection, and no part of that family.
    (
        "dbus",
        &[
            "alpheus-daemon",
            "alpheus-guard-tests",
            "alpheus-sources-dbus",
            "alpheus-session-bus",
            "alpheus-keyring-prompt",
            "alpheus-polkit",
        ],
    ),
    (
        "smithay-client-toolkit",
        &[
            "alpheus-card",
            "alpheus-daemon",
            "alpheus-guard-tests",
            "alpheus-keyring-prompt",
            "alpheus-lock",
            "alpheus-paint",
            "alpheus-pinentry",
            "alpheus-polkit-prompt",
            "alpheus-surface",
            "alpheus-wifi-qr",
        ],
    ),
    // The bar's painter shapes its text itself (`alpheus-bar/painter`).
    ("cosmic-text", &["alpheus-bar", "alpheus-daemon", "alpheus-paint", "alpheus-surface"]),
    // The launcher's ranker went to its crate with the matcher: the daemon names it no more.
    ("nucleo-matcher", &["alpheus-launcher"]),
];

/// A workspace package and the names of its dependencies, every kind (normal, dev, build).
pub struct Package {
    pub name: String,
    pub deps: Vec<String>,
}

/// The workspace's packages from `cargo metadata --no-deps --offline`.
pub fn metadata() -> Vec<Package> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .current_dir(root())
        .output()
        .expect("cargo metadata");
    assert!(out.status.success(), "cargo metadata failed");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadata JSON");
    let packages = v["packages"].as_array().expect("packages");
    packages
        .iter()
        .map(|p| Package {
            name: p["name"].as_str().unwrap_or("").to_string(),
            deps: p["dependencies"].as_array().into_iter().flatten().filter_map(|d| d["name"].as_str().map(str::to_string)).collect(),
        })
        .collect()
}

fn layer_of(name: &str) -> Option<Layer> {
    CRATES.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Every unclassified crate, every edge neither downward nor allowed, every allowed edge that is
/// gone, every confined crate named outside its allowance: one message each.
pub fn violations(packages: &[Package]) -> Vec<String> {
    let names: BTreeSet<&str> = packages.iter().map(|p| p.name.as_str()).collect();
    let mut out: Vec<String> = names.iter().filter(|n| layer_of(n).is_none()).map(|n| format!("crate {n} is not classified")).collect();
    let mut edges = BTreeSet::new();
    for p in packages {
        for d in p.deps.iter().filter(|d| names.contains(d.as_str())) {
            edges.insert((p.name.as_str(), d.as_str()));
        }
    }
    for &(from, to) in &edges {
        let down = matches!((layer_of(from), layer_of(to)), (Some(f), Some(t)) if f > t);
        if !down && !ALLOWED.contains(&(from, to)) {
            out.push(format!("edge {from} -> {to} does not go down a layer"));
        }
    }
    out.extend(ALLOWED.iter().filter(|e| !edges.contains(*e)).map(|(f, t)| format!("allowed edge {f} -> {t} is gone: remove its row")));
    for p in packages {
        for (confined, allowed) in CONFINED {
            if p.deps.iter().any(|d| d == confined) && !allowed.contains(&p.name.as_str()) {
                out.push(format!("{} names {confined}, confined to {allowed:?}", p.name));
            }
        }
    }
    out
}

#[test]
fn the_graph_only_depends_down() {
    assert_eq!(violations(&metadata()), Vec::<String>::new());
}

#[test]
fn every_crate_is_classified() {
    let members: BTreeSet<String> = metadata().into_iter().map(|p| p.name).collect();
    let classified: BTreeSet<String> = CRATES.iter().map(|(n, _)| n.to_string()).collect();
    assert_eq!(members, classified, "workspace members == CRATES, both ways");
}

#[test]
fn the_rule_bites() {
    let package = |name: &str, deps: &[&str]| Package { name: name.into(), deps: deps.iter().map(|d| d.to_string()).collect() };
    let canary = [
        package("alpheus-common", &[]),
        package("alpheus-paint", &["alpheus-common"]),
        package("alpheus-surface", &["alpheus-common", "alpheus-paint", "alpheus-base"]),
        package("alpheus-base", &["alpheus-common"]),
        package("alpheus-ipc", &["alpheus-common", "alpheus-base"]),
        package("alpheus-daemon", &["alpheus-launch"]),
        package("alpheus-guard-tests", &["alpheus-keyring-prompt"]),
        package("alpheus-keyring-prompt", &[]),
        package("alpheus-launch", &["alpheus-lock"]),
        package("alpheus-lock", &[]),
        package("alpheus-card", &["alpheus-daemon", "dbus"]),
        package("alpheus-unknown", &[]),
        package("alpheus-sources", &["dbus"]),
        package("alpheus-sources-dbus", &["alpheus-sources", "dbus"]),
        package("alpheus-compositor", &["alpheus-sources-dbus"]),
        package("alpheus-session-bus", &["alpheus-sources", "alpheus-sources-dbus", "dbus"]),
    ];
    // root -> root, model -> root, a confined crate outside its allowance, an unclassified crate;
    // then `dbus` in a source crate that is not a bus crate, and a source crate over a bus crate.
    // The bus crate itself, over `alpheus-sources` and `dbus`, is reported for neither, nor is the
    // session bus over it and `dbus`; the other way round is.
    assert_eq!(violations(&canary).len(), 6, "{:?}", violations(&canary));
    assert!(violations(&canary).iter().any(|v| v.starts_with("alpheus-sources names dbus")), "dbus outside the bus crates");
    assert!(!violations(&canary).iter().any(|v| v.starts_with("alpheus-sources-dbus names")), "the bus crate may");
    assert!(
        !violations(&canary).iter().any(|v| v.starts_with("alpheus-session-bus names") || v.starts_with("edge alpheus-session-bus")),
        "the session bus may"
    );
    let upward = [package("alpheus-sources-dbus", &["alpheus-session-bus"]), package("alpheus-session-bus", &["alpheus-sources-dbus"])];
    assert!(violations(&upward).iter().any(|v| v.starts_with("edge alpheus-sources-dbus -> alpheus-session-bus")), "one way only");
    assert!(violations(&canary[..2]).iter().any(|v| v.contains("is gone")), "a stale allowance is reported");
}
