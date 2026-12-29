//! The control center's boundaries, read from Cargo.lock: the terminal program carries no Wayland
//! and no painting.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Package → names of its direct dependencies, from Cargo.lock.
fn graph() -> BTreeMap<String, BTreeSet<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.lock");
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
fn the_tui_does_not_carry_wayland() {
    let f = closure(&graph(), "alpheus-center");
    assert!(f.contains("alpheus-common") && f.contains("ratatui"), "{f:?}");
    // The displays tab talks to the daemon over its socket: no output protocol, no launch client.
    for forbidden in ["wayland-client", "smithay-client-toolkit", "cosmic-text", "wayland-protocols-wlr", "alpheus-launch"] {
        assert!(!f.contains(forbidden), "the TUI pulls in {forbidden}");
    }
}

/// The control center is the `alpheus` terminal program alone (the layer-shell surface is gone,
/// 2026-12-01): it must not pay for painting or Wayland, neither in its binary nor in its libraries
/// (owner's decision, 2026-11-28).
#[test]
fn the_terminal_binary_does_not_carry_painting_or_wayland() {
    let g = graph();
    let f = closure(&g, "alpheus");
    assert!(f.contains("alpheus-center") && f.contains("ratatui"), "{f:?}");
    for forbidden in ["alpheus-paint", "cosmic-text", "wayland-client", "smithay-client-toolkit", "calloop-wayland-source", "xkeysym"] {
        assert!(!f.contains(forbidden), "the terminal binary pulls in {forbidden}");
    }
}
