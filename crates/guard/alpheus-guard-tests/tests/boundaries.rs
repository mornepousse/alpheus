//! The guard group's boundaries, read from Cargo.lock: the polkit agent draws nothing, the cards
//! carry no bus and no daemon, the QR encoder is one program's.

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

/// The polkit agent's resident sleeps on one bus connection and draws nothing: no Wayland, no font, no
/// terminal UI in its binary or its libraries (it stays tiny for ever: docs/features/polkit.md, "What it costs").
#[test]
fn the_polkit_agent_carries_no_wayland_nor_fonts() {
    let f = closure(&graph(), "alpheus-polkit");
    assert!(f.contains("alpheus-common") && f.contains("dbus"), "{f:?}");
    for forbidden in ["alpheus-paint", "smithay-client-toolkit", "cosmic-text", "wayland-client", "ratatui"] {
        assert!(!f.contains(forbidden), "the polkit agent pulls in {forbidden}");
    }
}

/// The card talks to polkit's helper through a socket or a pipe and to the compositor: it carries no
/// bus (the resident owns it), no daemon and no terminal UI.
#[test]
fn the_polkit_prompt_carries_no_dbus() {
    let f = closure(&graph(), "alpheus-polkit-prompt");
    assert!(f.contains("alpheus-paint") && f.contains("smithay-client-toolkit"), "{f:?}");
    for forbidden in ["dbus", "alpheus-daemon", "ratatui", "zbus"] {
        assert!(!f.contains(forbidden), "the polkit prompt pulls in {forbidden}");
    }
}

/// The QR encoder is the Wi-Fi QR card's alone: no other program pays for it (docs/features/network.md).
#[test]
fn qrcodegen_stays_in_the_wifi_qr_program() {
    let g = graph();
    assert!(closure(&g, "alpheus-wifi-qr").contains("qrcodegen"), "the Wi-Fi QR program carries its encoder");
    for p in g.keys().filter(|p| p.starts_with("alpheus") && *p != "alpheus-wifi-qr") {
        assert!(!closure(&g, p).contains("qrcodegen"), "{p} pulls in qrcodegen");
    }
}

/// The card reads nmcli through the executor and draws on a layer-shell card: no bus, no daemon, no
/// terminal UI.
#[test]
fn the_wifi_qr_program_carries_no_bus_nor_daemon() {
    let f = closure(&graph(), "alpheus-wifi-qr");
    assert!(f.contains("alpheus-card") && f.contains("alpheus-common"), "{f:?}");
    for forbidden in ["dbus", "zbus", "alpheus-daemon", "ratatui"] {
        assert!(!f.contains(forbidden), "the Wi-Fi QR program pulls in {forbidden}");
    }
}
