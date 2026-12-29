//! The core group's boundaries, read from Cargo.lock: the foundation carries no display
//! dependency, the painting and surface crates carry no toolkit and no bus. Each product group
//! pins its own programs beside itself (the daemon's in alpheus-arch).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Package → names of its direct dependencies, from Cargo.lock.
pub fn graph() -> BTreeMap<String, BTreeSet<String>> {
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
pub fn closure(g: &BTreeMap<String, BTreeSet<String>>, root: &str) -> BTreeSet<String> {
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
fn the_foundation_carries_no_display_dependency() {
    let f = closure(&graph(), "alpheus-common");
    for forbidden in ["ratatui", "crossterm", "wayland-client", "smithay-client-toolkit", "cosmic-text"] {
        assert!(!f.contains(forbidden), "alpheus-common pulls in {forbidden}");
    }
}

/// The painting core is shared by the bar and the control center's surface: it carries the font
/// stack and nothing of a UI toolkit or a bus, so neither side drags the other's world in.
#[test]
fn the_paint_crate_carries_neither_ratatui_nor_dbus() {
    let f = closure(&graph(), "alpheus-paint");
    assert!(f.contains("alpheus-common") && f.contains("cosmic-text"), "{f:?}");
    for forbidden in ["ratatui", "crossterm", "dbus", "dbus-crossroads", "zbus"] {
        assert!(!f.contains(forbidden), "alpheus-paint pulls in {forbidden}");
    }
}

/// What a surface of alpheus shares (the grid, its painting, keys, timers) is drawn by the bar and
/// by the lock: no toolkit, no bus, so the lock never compiles the bar to use it.
#[test]
fn the_surface_crate_carries_neither_ratatui_nor_dbus() {
    let f = closure(&graph(), "alpheus-surface");
    assert!(f.contains("alpheus-paint") && f.contains("unicode-width"), "{f:?}");
    for forbidden in ["ratatui", "crossterm", "dbus", "dbus-crossroads", "zbus", "nucleo-matcher", "alpheus-daemon"] {
        assert!(!f.contains(forbidden), "alpheus-surface pulls in {forbidden}");
    }
}
