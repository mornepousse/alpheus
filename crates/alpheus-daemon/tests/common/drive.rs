//! Gesture drivers the memory suite and the CPU suite share: the daemon started on a headless
//! sway, a notification, a hotplug cycle, the Tools menu's fixtures. Moved here from
//! `tests/memory*` unchanged.

use super::displays::snapshot_until;
use super::{
    Backend, Daemon, DaemonOptions, FakeAp, FakeHyprland, FakeNetworkManager, Peer, PrivateBus, PwDump, SIGNATURE, Sway, TempDir,
    binary_knows, daemon_binary, start_daemon_with, wait_until_executable,
};
use alpheus_common::displays::wire::TrialState;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const DELAY: Duration = Duration::from_secs(10);

/// The bar with the OSD: the volume module (the sound source either way). A 5 s timeout, so the
/// pill is still up when its PSS is read.
pub const OSD_BAR: &str = "modules = [\"workspaces\", \"window\", \"volume\", \"osd\", \"clock\"]\n[osd]\ntimeout_ms = 5000\n";

pub fn start(
    name: &str,
    outputs: u32,
    bus: &PrivateBus,
    session: Option<&PrivateBus>,
    bar_toml: Option<&str>,
    pw_dump: PwDump,
) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, outputs);
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml,
            system_bus: Some(&bus.address),
            session_bus: session.map(|s| s.address.as_str()),
            pw_dump,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for(&format!("bar placed on HEADLESS-{outputs}"), DELAY), "{:?}", d.log());
    (sway, hypr, d)
}

/// `Notify` from `peer` (fictional texts, a two-line body): the id.
pub fn notify(peer: &Peer, app: &str, summary: &str, urgency: u8, expire_ms: i32) -> u32 {
    let mut hints = dbus::arg::PropMap::new();
    hints.insert("urgency".to_string(), dbus::arg::Variant(Box::new(urgency) as Box<dyn dbus::arg::RefArg>));
    let m = dbus::Message::new_method_call(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
    )
    .unwrap()
    .append3(app, 0u32, "")
    .append3(summary, "A fictional first line of the body.\nAnd a second one.", Vec::<&str>::new())
    .append2(hints, expire_ms);
    peer.call(m).unwrap().read1::<u32>().unwrap()
}

/// Waits (10 s at most) until the daemon owns `org.freedesktop.Notifications` on `session`.
pub fn wait_for_the_notification_server(session: &PrivateBus) {
    let peer = Peer::connect(session);
    let t = Instant::now();
    loop {
        let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner")
            .unwrap()
            .append1("org.freedesktop.Notifications");
        if peer.call(m).unwrap().read1::<bool>().unwrap() {
            return;
        }
        assert!(t.elapsed() < DELAY, "the daemon never took org.freedesktop.Notifications");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 40 fictional access points (the detail lists 32), two in three WPA2, one saved.
pub fn forty_networks() -> Vec<FakeAp> {
    (1..=40).map(|n| FakeAp::new(&format!("Reseau-Test-{n:02}"), (n * 2) as u8, n % 3 != 0)).collect()
}

/// Waits until the fake NetworkManager has listed the saved profiles twice for each of `n` opens:
/// the `n`-th open of the detail is read (they come last). The panel's VPN row lists them too, once
/// per open, beside the Wi-Fi detail's own listing.
pub fn detail_read(nm: &FakeNetworkManager, n: usize) -> bool {
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if nm.calls().iter().filter(|c| c.starts_with("ListConnections ")).count() >= 2 * n {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The Wi-Fi measurements' bar: the network module and the panel (the D-Bus thread and the Wi-Fi tap
/// are there either way); `[osd] backlight_dir` a fake directory of the test's own, never /sys.
pub fn wifi_bar(backlight_dir: &Path) -> String {
    format!("modules = [\"network\", \"quick\", \"clock\"]\n[osd]\nbacklight_dir = {:?}\n", backlight_dir.display().to_string())
}

/// A fake backlight directory: one device at 75 %.
pub fn fake_backlight(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    let device = dir.0.join("panel");
    std::fs::create_dir_all(&device).unwrap();
    std::fs::write(device.join("brightness"), "75\n").unwrap();
    std::fs::write(device.join("max_brightness"), "100\n").unwrap();
    dir
}

/// A displays.toml placing the plugged head `Headless output <n>` (the headless backend's counter)
/// left of HEADLESS-1 (described `first`), and HEADLESS-1 alone where that left it. The plug
/// applies a profile, each time a real one: the plugged head is a new screen, so each plug is a
/// new set of screens, never held back by the limit of 3 automatic applies per set per minute.
/// The unplug brings back the same set, {HEADLESS-1}, every cycle: its profile matches, but the
/// layout is normalised to start at (0, 0) (`geometry.rs`), so "alone" means HEADLESS-1 at (0, 0)
/// while sway leaves it at (1920, 0): a real apply, sent at the end of the 500 ms debounce and
/// counted against the limit, so from the 4th cycle of a minute it is skipped (one line logged) and
/// the head stays at (1920, 0). Two profiles, a real file's size: the
/// file is read at each debounce end, so its parse's own heap peak stays out of what the cycles
/// measure. (The unplug's apply is what `tests/cpu/displays.rs` reads; `hotplug_profiles_right`
/// is the layout where neither the plug nor the unplug sends one.)
pub fn hotplug_profiles(first: &str, n: usize) -> String {
    format!(
        "[[profile]]\nname = \"Alone\"\n[[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 1920, y = 0 }}\n\
         [[profile]]\nname = \"Desk\"\n\
         [[profile.display]]\ndescription = \"Headless output {n}\"\nmode = \"1920x1080@0\"\nplacement = {{ x = 0, y = 0 }}\n\
         [[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 1920, y = 0 }}\n"
    )
}

/// `hotplug_profiles` with the plugged head `Headless output <n>` to the right of HEADLESS-1, which
/// stays at (0, 0) in both profiles: the lone profile is already what is shown when the head goes, so
/// the unplug sends no apply and `too_many_applies` (3 a minute per set) never comes into a long run.
pub fn hotplug_profiles_right(first: &str, n: usize) -> String {
    format!(
        "[[profile]]\nname = \"Alone\"\n[[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 0, y = 0 }}\n\
         [[profile]]\nname = \"Desk\"\n\
         [[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 0, y = 0 }}\n\
         [[profile.display]]\ndescription = \"Headless output {n}\"\nmode = \"1920x1080@0\"\nplacement = {{ x = 1280, y = 0 }}\n"
    )
}

/// `hotplug_profiles_right` with the plugged head below HEADLESS-1, at (0, 720), and scaled 1.25,
/// instead of where the compositor puts it, (1280, 0) at scale 1: the plug is a real apply
/// (position and scale through `zwlr_output_configuration_v1`; a headless head has no other mode
/// to ask for) while the unplug stays a no-op (the lone profile is what is shown), so the three
/// automatic applies a minute `too_many_applies` allows are never met: each plugged set is new.
pub fn hotplug_profiles_below(first: &str, n: usize) -> String {
    hotplug_profiles_right(first, n).replace("placement = { x = 1280, y = 0 }", "scale = 1.25\nplacement = { x = 0, y = 720 }")
}

/// The `n`th apply cycle: one screen plugged and moved below the first, scaled, by its profile (the
/// wait is the changed position and scale, so one apply per cycle is proven), then unplugged with
/// no apply after. Same counter as `plug_unplug`.
pub fn plug_applied(sway: &Sway, d: &Daemon, first: &str, n: usize) {
    std::fs::write(sway.runtime.join("config/alpheus/displays.toml"), hotplug_profiles_below(first, n + 2)).unwrap();
    sway.command("create_output");
    let s = snapshot_until(sway, d, |s| {
        s.outputs.len() == 2
            && s.trial == TrialState::None
            && s.outputs
                .iter()
                .any(|o| o.name != "HEADLESS-1" && o.active.as_ref().is_some_and(|a| (a.x, a.y, a.scale.0) == (0, 720, 1250)))
    });
    let plugged = s.outputs.iter().find(|o| o.name != "HEADLESS-1").expect("the plugged head").name.clone();
    sway.command(&format!("output {plugged} unplug"));
    snapshot_until(sway, d, |s| s.outputs.len() == 1 && s.trial == TrialState::None);
}

/// The `n`th plug and unplug cycle: one screen plugged, then unplugged, with no apply at all. The
/// profiles are `hotplug_profiles_right`: the plugged head already sits where the compositor puts
/// it (1280, 0) at its default mode, and the unplug leaves HEADLESS-1 at (0, 0), where the lone
/// profile puts it, so neither sends an apply and any number of cycles fits the limit. The backend's counter, in the
/// plugged head's description, runs two ahead (HEADLESS-1 is `Headless output 1`, the first plugged
/// one `Headless output 3`).
pub fn plug_unplug(sway: &Sway, d: &Daemon, first: &str, n: usize) {
    std::fs::write(sway.runtime.join("config/alpheus/displays.toml"), hotplug_profiles_right(first, n + 2)).unwrap();
    sway.command("create_output");
    let s = snapshot_until(sway, d, |s| {
        s.outputs.len() == 2
            && s.trial == TrialState::None
            && s.outputs
                .iter()
                .all(|o| o.active.as_ref().is_some_and(|a| (a.x, a.y) == if o.name == "HEADLESS-1" { (0, 0) } else { (1280, 0) }))
    });
    let plugged = s.outputs.iter().find(|o| o.name != "HEADLESS-1").expect("the plugged head").name.clone();
    sway.command(&format!("output {plugged} unplug"));
    snapshot_until(sway, d, |s| s.outputs.len() == 1 && s.trial == TrialState::None);
}

/// A folder of three empty images and a fake setter (never a real one) that, handed a file,
/// appends its PID to `<runtime>/setter-pids` and sleeps as swaybg would (`wait_until_executable`
/// runs it bare once: it then exits at once); `remembered` saved in the harness's own state
/// directory. Returns the daemon's launcher.toml.
pub fn wallpaper_mem_setup(sway: &Sway, remembered: Option<&str>) -> String {
    wallpaper_setup(sway, remembered, "")
}

/// `wallpaper_mem_setup` whose setter first burns CPU (a shell loop of ~300k iterations) before it
/// sleeps, so the daemon's `children_ticks` delta over a replacement is not 0 by construction.
pub fn wallpaper_burning_setup(sway: &Sway, remembered: Option<&str>) -> String {
    wallpaper_setup(sway, remembered, "i=0\nwhile [ $i -lt 300000 ]; do i=$((i+1)); done\n")
}

fn wallpaper_setup(sway: &Sway, remembered: Option<&str>, burn: &str) -> String {
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for f in ["a.png", "b.png", "c.png"] {
        std::fs::write(walls.join(f), b"").unwrap();
    }
    let pids = sway.runtime.join("setter-pids");
    let setter =
        tools_mem_script(sway, "fake-setter", &format!("[ -n \"$1\" ] || exit 0\necho $$ >> '{}'\n{burn}exec sleep 600", pids.display()));
    wait_until_executable(&setter);
    if let Some(name) = remembered {
        alpheus_daemon::state_file::save_wallpaper(&sway.runtime.join("state/alpheus"), name).unwrap();
    }
    format!("[wallpaper]\ndir = {:?}\nset = [{:?}, \"{{file}}\"]\n", walls.display().to_string(), setter.display().to_string())
}

/// The fake setters' PIDs, in the order they started (this test's own children, the only
/// processes it reads).
pub fn setter_pids(sway: &Sway) -> Vec<i32> {
    std::fs::read_to_string(sway.runtime.join("setter-pids")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
}

/// Whether this test's fake setter `pid` still runs (a zombie does not).
pub fn setter_alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|s| s.rsplit_once(')').is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z')))
}

pub fn tools_mem_start(name: &str, bus: &PrivateBus) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let on = tools_mem_script(&sway, "fake-on", "exit 0");
    wait_until_executable(&on);
    let run = tools_mem_script(&sway, "fake-run", "exit 0");
    wait_until_executable(&run);
    let (bar, mut launcher_toml) = tools_mem_config(&on, &run);
    // `[wallpaper]` set (its entry shown, its folder never stat'ed nor read): only for a
    // daemon that knows the table (a base build would refuse the whole file).
    if binary_knows(&daemon_binary(), "wallpaper.dir must be") {
        let walls = sway.runtime.join("walls");
        std::fs::create_dir_all(&walls).unwrap();
        for i in 0..20 {
            std::fs::write(walls.join(format!("{i:02}.png")), b"").unwrap();
        }
        launcher_toml.push_str(&format!(
            "[wallpaper]\ndir = {:?}\nset = [{:?}, \"{{file}}\"]\n",
            walls.display().to_string(),
            run.display().to_string()
        ));
    }
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&bar),
            launcher_toml: Some(&launcher_toml),
            system_bus: Some(&bus.address),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, d)
}

/// A bar that makes every built-in shown (quick, notifications, timer, the two toggles, the
/// session commands, the clipboard) and a launcher.toml with 40 user entries in 6 categories,
/// the first 16 with a `state` (the reader's bound), the other 24 with 5 fixed choices (a state
/// and choices exclude each other).
pub fn tools_mem_config(on: &Path, run: &Path) -> (String, String) {
    let bar = format!(
        "modules = [\"workspaces\", \"window\", \"quick\", \"notifications\", \"timer\", \"clock\"]\n[clipboard]\nenabled = true\n\
         [quick]\nkeep_awake = {{ toggle = [{run:?}], state = \"process:sleep\" }}\n\
         night_light = {{ toggle = [{run:?}], state = \"file:/nonexistent\" }}\n",
        run = run.display().to_string()
    );
    let mut launcher = String::from("[tools]\n");
    for c in 0..6 {
        launcher.push_str(&format!("[[tools.category]]\nname = \"Category {c}\"\n"));
    }
    // A state excludes choices (validation): the first 16 entries carry a state, the other 24 five choices.
    for i in 0..40 {
        let run_line = if i < 16 {
            format!("[{:?}]", run.display().to_string())
        } else {
            format!("[{:?}, \"{{choice}}\"]", run.display().to_string())
        };
        launcher.push_str(&format!("[[tools.entry]]\nname = \"Entry {i}\"\ncategory = \"Category {}\"\nrun = {run_line}\n", i % 6));
        if i < 16 {
            launcher.push_str(&format!("state = [{:?}]\n", on.display().to_string()));
        } else {
            launcher.push_str("choices = [\"one\", \"two\", \"three\", \"four\", \"five\"]\n");
        }
    }
    (bar, launcher)
}

/// An executable `<runtime>/bin/<name>` with `body` (after the shebang).
pub fn tools_mem_script(sway: &Sway, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = sway.runtime.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}
