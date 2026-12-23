//! Workspace boundaries, read from Cargo.lock: the foundation carries no
//! display dependency, the TUI does not carry Wayland (and the
//! daemon does not carry ratatui).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Package → names of its direct dependencies, from Cargo.lock.
pub fn graph() -> BTreeMap<String, BTreeSet<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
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

#[test]
fn the_daemon_does_not_carry_ratatui() {
    let f = closure(&graph(), "alpheus-daemon");
    assert!(f.contains("alpheus-common"), "{f:?}");
    for forbidden in ["ratatui", "crossterm"] {
        assert!(!f.contains(forbidden), "the daemon pulls in {forbidden}");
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

/// The workspace's crates, from the root `Cargo.toml`'s `[workspace] members` (the last component of
/// each path, which is the package's name): a new crate is covered by the boundary tests below
/// until it is listed as an exception, with its reason.
fn members() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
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
    (
        "alpheus-status",
        "the media players it models are MPRIS's, read through alpheus-session-bus (split-in-place §a.2: the media leaf may name session-bus): the daemon's own dbus, linked and never named",
    ),
    ("alpheus-polkit", "the polkit agent owns one bus connection (it registers with polkit and answers its calls)"),
    ("alpheus-keyring-prompt", "gcr's prompter is started by D-Bus and serves its session-bus interface"),
];

/// The crates that may carry `nucleo-matcher` besides the daemon.
const NUCLEO_EXCEPTIONS: &[(&str, &str)] = &[];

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
/// and alpheus-common only — no Wayland, no fonts, no TUI, no D-Bus, no
/// matcher, no keyboard library.
#[test]
fn alpheus_launch_stays_tiny() {
    let g = graph();
    let direct: Vec<&str> = g["alpheus-launch"].iter().map(String::as_str).collect();
    assert_eq!(direct, ["alpheus-common"], "alpheus-launch's direct dependencies");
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

/// The QR encoder is the Wi-Fi QR card's alone: no other program pays for it (docs/features/network.md).
#[test]
fn qrcodegen_stays_in_the_wifi_qr_program() {
    let g = graph();
    assert!(closure(&g, "alpheus-wifi-qr").contains("qrcodegen"), "the Wi-Fi QR program carries its encoder");
    for p in members().iter().filter(|m| *m != "alpheus-wifi-qr") {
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
