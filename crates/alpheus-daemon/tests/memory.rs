//! Startup PSS < 15 MB (firm),
//! < 15 MB at steady state and no growth, under a busy compositor and a
//! busy PipeWire; at rest with the resources module hidden, no wake-up —
//! none at all for the sound and D-Bus threads; with resources, the loop
//! wakes at the configured interval, no faster; threads counted, none left
//! behind when the system bus restarts. The system bus is a private
//! dbus-daemon (no NetworkManager, UPower nor BlueZ on it: those modules
//! stay hidden), pw-dump a script printing the fixtures.
//!
//! **Release only.** These budgets are tuned against the release binary —
//! the daemon ships in release, and a debug build inflates PSS by roughly
//! 2x (measured 2026-10-05: "everything" startup 17.4 MB debug vs 7.8 MB
//! release), which would either fail a budget tuned for release or pass
//! one loosened to fit debug, neither of them the figure that matters.
//! `require_release` below panics with this same command if it's missing:
//! `nix develop -c cargo test --release -p alpheus-daemon --test memory -- --ignored --test-threads=1`

mod common;

use alpheus_common::displays::wire::{self, TrialState};
use alpheus_common::displays::{Active, Step};
use alpheus_common::launcher_ipc::{
    CaptureVerb, DmenuFlags, DndVerb, QuickVerb, Reply, Request, TimerVerb, WallpaperVerb, encode_request, socket_path,
};
use alpheus_common::theme::presets::preset;
use common::bluez::FakeBluez;
use common::displays::{displays, output, outputs_snapshot, snapshot_until};
use common::fake_mango::FakeMango;
use common::mpris::{FakePlayer, Spec as PlayerSpec};
use common::sni::{FakeItem, Spec};
use common::{
    AG06_SINK, Backend, Daemon, DaemonOptions, FakeAp, FakeHyprland, FakeNetworkManager, FakeSystemd, FakeVpn, NmChange, Peer, PrivateBus,
    PwDump, SIGNATURE, Sway, TempDir, UUID_HOME, VirtualKeyboard, Workstation, assert_no_spin, binary_knows, capture_delta, capture_gone,
    daemon_binary, fake_env_recorder, fake_recorder, fake_source, fake_stdin_recorder, launcher, pw_dump_send, shield_record, shield_stub,
    start_daemon_with, volume_delta, wait_until_executable, write_atomically, wtype, wtype_spawn,
};
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DELAY: Duration = Duration::from_secs(10);
/// Startup PSS budget: firm (2026-10-04, Q13). Never raised: a figure
/// above it is reported to the maintainer with `startup_pss_per_source`'s breakdown.
const STARTUP_MAX_KB: u64 = 15 * 1024;

/// Refuses to measure PSS on a debug build (module doc: roughly 2x
/// inflated, in either direction against a budget tuned for release).
/// Takes the flag rather than reading `cfg!` itself so the decision stays
/// a plain, testable function.
fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these PSS budgets are tuned for the release binary (debug roughly doubles it) — \
         nix develop -c cargo test --release -p alpheus-daemon --test memory -- --ignored --test-threads=1"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    let panicked = std::panic::catch_unwind(|| require_release(true)).is_err();
    assert!(panicked, "a debug build must refuse to run these budget tests");
}

/// Every module but the resources, which tick by design. `interval = 1`: a
/// timer started although the module is hidden would tick 5 times in 5 s.
const AT_REST: &str =
    "modules = [\"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \"clock\"]\n[resources]\ninterval = 1\n";

/// 24 different glyphs per title: over 700 titles, the 4,096 md icons of
/// the Nerd Font all cycle through (the glyph cache must stay bounded).
fn varied_glyphs(n: u64) -> String {
    (0..24u64).filter_map(|i| char::from_u32(0xF0001 + ((n * 24 + i) % 4096) as u32)).collect()
}

fn event(n: u64) -> String {
    match n % 4 {
        0 => format!("activewindow>>firefox,Title {n} {} — 日本語 🦀\n", varied_glyphs(n)),
        1 => "workspacev2>>2,2\n".to_string(),
        2 => format!("windowtitlev2>>583d9c60da90,Title {n}\n"),
        _ => "urgent>>583d9d5fd540\n".to_string(),
    }
}

fn pump(hypr: &FakeHyprland, duration: Duration, n: &mut u64) {
    let t = Instant::now();
    while t.elapsed() < duration {
        hypr.write(&event(*n));
        *n += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start(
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

/// 5 KDE-style items, 2 Qt-style, 2 Chromium-style, 1 Steam-like: the
/// population startup and rest are measured against.
fn ten_fakes(session: &PrivateBus) -> Vec<FakeItem> {
    let mut items: Vec<FakeItem> = (1..=5).map(|n| FakeItem::start(session, Spec::kde(n))).collect();
    items.push(FakeItem::start(session, Spec::qt()));
    items.push(FakeItem::start(session, Spec::qt()));
    items.push(FakeItem::start(session, Spec::chromium()));
    items.push(FakeItem::start(session, Spec::chromium()));
    items.push(FakeItem::start(session, Spec::steam()));
    items
}

/// Waits (10 s at most) until someone owns `org.kde.StatusNotifierWatcher`
/// on `bus` (the same check as the headless tests).
fn wait_for_the_watcher(bus: &PrivateBus) {
    let peer = Peer::connect(bus);
    let t = Instant::now();
    loop {
        let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner")
            .unwrap()
            .append1("org.kde.StatusNotifierWatcher");
        if peer.call(m).unwrap().read1::<bool>().unwrap() {
            return;
        }
        assert!(t.elapsed() < DELAY, "the daemon never took the watcher name");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The daemon's tray is connected and its watcher serves: only then may a
/// fake register (a KDE-style fake asks the watcher's ProtocolVersion, a
/// Chromium-style one IsStatusNotifierHostRegistered, once — neither retries).
fn tray_up(d: &Daemon, session: &PrivateBus) {
    assert!(d.wait_for("tray: on the session bus", DELAY), "{:?}", d.log());
    wait_for_the_watcher(session);
}

/// `tray_up`, the ten fakes, then all ten shown: nothing is measured on a
/// half-populated tray.
fn populate(d: &Daemon, session: &PrivateBus) -> Vec<FakeItem> {
    tray_up(d, session);
    let items = ten_fakes(session);
    assert!(d.wait_for("tray: icons shown: 10", DELAY), "{:?}", d.log());
    items
}

/// Once every icon is shown: the last Gets' buffers and startup's own
/// release_memory settle (the same 3 s as pss_under_budget_and_stable).
const TRAY_SETTLE: Duration = Duration::from_secs(3);

/// ≈ 300 synthetic applications, each with an action: the size of a real
/// desktop's catalog (a large desktop has about that many). Synthetic only (no capture).
fn many_apps() -> Vec<(String, String)> {
    (0..300)
        .map(|i| {
            (
                format!("alpheus-synthetic-{i}.desktop"),
                format!(
                    "[Desktop Entry]\nType=Application\nName=Synthetic app {i}\nGenericName=Generic thing {i}\nKeywords=one;two;three;\nExec=synthetic-{i} %U\nActions=new;\n\n[Desktop Action new]\nName=New window\nExec=synthetic-{i} --new\n"
                ),
            )
        })
        .collect()
}

/// `launcher_toml` builds launcher.toml from the sway runtime directory (a fake source lives in it).
fn start_launcher(
    name: &str,
    bus: &PrivateBus,
    bar_toml: Option<&str>,
    apps: &[(String, String)],
    launcher_toml: Option<&dyn Fn(&Path) -> String>,
) -> (Sway, FakeHyprland, Daemon) {
    let files: Vec<(&str, &str)> = apps.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let toml = launcher_toml.map(|build| build(&sway.runtime));
    let options = DaemonOptions {
        bar_toml,
        system_bus: Some(&bus.address),
        desktop_files: &files,
        launcher_toml: toml.as_deref(),
        ..DaemonOptions::default()
    };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, hypr, d)
}

/// Open, then close, through the socket like Mod+Space: the n-th open and
/// the n-th close (of any reason).
fn cycle(sway: &Sway, d: &Daemon, n: usize) {
    assert_eq!(launcher(sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    // Past the toggle debounce: a Toggle right after the open is Hyprland's press-bind refire.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(launcher(sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
}

/// Open through the socket, close with a real Escape typed by wtype: the
/// keyboard is bound (keymap, compose table), and the key that closes arms
/// sctk's repeat timer — what toggle cycles never touch.
fn key_cycle(sway: &Sway, d: &Daemon, n: usize) {
    assert_eq!(launcher(sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    assert!(wtype(sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
    let log = d.log();
    let last = log.iter().rev().find(|l| l.contains("launcher closed ("));
    assert!(last.is_some_and(|l| l.contains("(escape)")), "closed by the key, not otherwise: {last:?}");
}

/// Every module, the launcher's included, as a `modules` list: `startup_pss_per_source`'s
/// "everything" case and `EVERYTHING`, one literal for both.
macro_rules! every_module {
    () => {
        "\"launcher\", \"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \"resources\", \"timer\", \"clock\""
    };
}

/// Every module that rests (no resources: they tick by design), the displays module left out.
macro_rules! resting_modules {
    () => {
        "\"launcher\", \"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \"clock\""
    };
}

/// Waits until the loop's wake-up count holds still for 300 ms (a redraw and its frame callback
/// done; 5 s at most).
fn quiet_loop(d: &Daemon) {
    let t = Instant::now();
    let mut last = d.main_thread_wakeups();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let now = d.main_thread_wakeups();
        if now == last {
            return;
        }
        assert!(t.elapsed() < DELAY, "the loop never settled: {:?}", d.log());
        last = now;
    }
}

/// Waits until the daemon has sent the fake Mango both watch lines (5 s at most): a figure taken
/// before would measure a daemon not reading it yet.
fn wait_until_read(fake: &FakeMango, d: &Daemon) {
    let t = Instant::now();
    while fake.requests() != ["watch all-clients", "watch all-monitors"] {
        assert!(t.elapsed() < DELAY, "the daemon never read the fake Mango: {:?} {:?}", fake.requests(), d.log());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The bell and the server on the bar's own session link (tray off).
const NOTIFY_BAR: &str = "modules = [\"workspaces\", \"window\", \"notifications\", \"clock\"]\n";

/// Waits (10 s at most) until the daemon owns `org.freedesktop.Notifications` on `session`.
fn wait_for_the_notification_server(session: &PrivateBus) {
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

/// `Notify` from `peer` (fictional texts, a two-line body): the id.
fn notify(peer: &Peer, app: &str, summary: &str, urgency: u8, expire_ms: i32) -> u32 {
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

/// Every module, the launcher's included: `startup_pss_per_source`'s "everything" case.
const EVERYTHING: &str = concat!("modules = [", every_module!(), "]\n");

/// Polls `d.threads()` every 100 ms until two consecutive reads agree, or
/// `timeout` elapses: a bounded wait for "settled" instead of a fixed
/// sleep, which either undershoots (flaky on a loaded machine) or
/// overshoots (slow on every run alike) a one-off delay.
/// Stable means 3 equal consecutive readings, 100 ms apart, never trusted
/// before 500 ms have passed: a single repeat (the old rule) could land on
/// a transient plateau mid-startup (a thread about to spawn, between two
/// polls) and report that count as final.
fn wait_for_stable_threads(d: &Daemon, timeout: Duration) -> usize {
    const MIN_WAIT: Duration = Duration::from_millis(500);
    const STABLE_READINGS: u32 = 3;
    let t = Instant::now();
    let mut last = d.threads();
    let mut streak = 1;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let now = d.threads();
        streak = if now == last { streak + 1 } else { 1 };
        last = now;
        if (streak >= STABLE_READINGS && t.elapsed() >= MIN_WAIT) || t.elapsed() >= timeout {
            return now;
        }
    }
}

/// No loop-thread and no whole-daemon wake-up, no spin, in `rest` from now (the caller keeps the
/// window away from the minute: the clock is the only timer left).
fn displays_rest(d: &Daemon, rest: Duration, what: &str) {
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(rest);
    assert_no_spin(d.cpu_ticks() - ticks, rest, what);
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest {what} ({rest:?}): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups {what}: a debounce, watchdog or trial timer left armed");
    assert_eq!(delta, 0, "{delta} wake-ups of the daemon {what}");
}

/// The bar without the resources timer: the clock is the only timer, which `away_from_the_minute` avoids.
const AT_REST_NO_RESOURCES: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

/// Sleeps until a `window` starting now fits inside one minute, 2 s from
/// each boundary: the clock (the only timer at rest without resources) then
/// never ticks inside the measurement, and any loop-thread wake-up is a fault.
fn away_from_the_minute(window: Duration) {
    let into = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() % 60;
    if into < 2 {
        std::thread::sleep(Duration::from_secs(2 - into));
    } else if !fits_the_minute(window) {
        std::thread::sleep(Duration::from_secs(60 - into + 2));
    }
}

/// Whether a `window` starting now fits inside one minute, 2 s from each boundary
/// (`away_from_the_minute`'s rule), without sleeping.
fn fits_the_minute(window: Duration) -> bool {
    let into = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() % 60;
    into >= 2 && into + window.as_secs() + 2 < 60
}

/// Past the daemon's TOGGLE_DEBOUNCE (250 ms): a verb right after the verb opened the panel is
/// ignored, so a close waits this long.
const PAST_DEBOUNCE: Duration = Duration::from_millis(300);

/// The leak bounds of the Wi-Fi and VPN details on anonymous memory, in KB (`anon_kb`). Three
/// release runs (2026-11-15): closed over rest, Wi-Fi +84…+100 and VPN
/// +60…+68 (the main heap: most likely the painter's glyph caches, bounded by MAX_CACHE); 10
/// more cycles over closed, Wi-Fi +0…+40 and VPN +4…+72. A leak of 300 KB per open fails both
/// tests at the close, one of 30 KB per open fails the cycles.
const ANON_CLOSED: u64 = 256;

const ANON_CYCLED: u64 = 128;

/// An executable `<runtime>/bin/<name>` with `body` (after the shebang).
fn tools_mem_script(sway: &Sway, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = sway.runtime.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// The power menu's bars: the button and the clock, with two `[[power.entry]]` rows after the
/// default three (their command, `true`, never runs: no test activates them), then the clock alone
/// (the baseline).
const POWER_BAR: &str = "modules = [\"power\", \"clock\"]\n[[power.entry]]\nname = \"Row one\"\nrun = [\"true\"]\n[[power.entry]]\nname = \"Row two\"\nrun = [\"true\"]\nconfirm = true\n";
const NO_POWER_BAR: &str = "modules = [\"clock\"]\n";
/// `POWER_BAR` with countdowns: 5 s for the rows that ask, and 5 s of its own for "Row one" (the
/// fourth row), which counts down at its first press. Reboot and Power off run `true`, so a
/// countdown that reaches its end runs nothing that matters (the harness PATH has neither
/// `systemctl` nor `loginctl` anyway).
const POWER_COUNTDOWN_BAR: &str = "modules = [\"power\", \"clock\"]\n[quick]\nreboot = [\"true\"]\npoweroff = [\"true\"]\n\
                                   [power]\ncountdown = 5\n[[power.entry]]\nname = \"Row one\"\nrun = [\"true\"]\ncountdown = 5\n\
                                   [[power.entry]]\nname = \"Row two\"\nrun = [\"true\"]\nconfirm = true\n";
/// The menu's fourth row ("Row one"), cell 4: as `POWER_OFF_ROW`, one row lower.
const ROW_ONE: (u32, u32) = (POWER_OFF_ROW.0, POWER_OFF_ROW.1 + 22);
/// The power button: cell 1 of the bar.
const POWER_BUTTON: (u32, u32) = (12, 10);
/// The menu's third row (Power off, with the default `[quick]`), cell 4: the menu hangs from cell 1
/// (≈ 8 px), under the 22 px bar, its frame ≈ 4 px at the sides and ≈ 7 px at the top, ≈ 8.4 px
/// cells, 22 px rows (headless_session.rs's `popup_cell`).
const POWER_OFF_ROW: (u32, u32) = (8 + 4 + (4 * 84 + 42) / 10, 22 + 7 + 2 * 22 + 11);

/// PSS in KB by kind of mapping from /proc/<pid>/smaps: font files, the binary, the heap, the rest.
/// Printed for the report (is the module's cost the ⏻ glyph's fallback face?), never asserted.
fn smaps_breakdown(d: &Daemon) -> String {
    let t = std::fs::read_to_string(format!("/proc/{}/smaps", d.pid())).unwrap();
    let (mut fonts, mut binary, mut heap, mut other) = (0u64, 0u64, 0u64, 0u64);
    let mut kind = 3;
    for line in t.lines() {
        if let Some(rest) = line.strip_prefix("Pss:") {
            let kb: u64 = rest.trim().trim_end_matches("kB").trim().parse().unwrap_or(0);
            match kind {
                0 => fonts += kb,
                1 => binary += kb,
                2 => heap += kb,
                _ => other += kb,
            }
        } else if line.contains('-') && line.split_whitespace().next().is_some_and(|r| r.contains('-') && !r.ends_with(':')) {
            let l = line.to_lowercase();
            kind = if [".ttf", ".otf", ".ttc"].iter().any(|e| l.contains(e)) {
                0
            } else if l.contains("alpheus-demon") {
                1
            } else if l.contains("[heap]") {
                2
            } else {
                3
            };
        }
    }
    format!("fonts {fonts}, binary {binary}, heap {heap}, other {other}")
}

/// The daemon's anonymous memory in KB (smaps `Anonymous`, every mapping but the shm pools): the
/// heap, the thread arenas, the stacks and the binary's written data pages, never a file's page.
/// A leak bound on it does not move with page-cache fault-around (the kernel maps up to 64 KB of
/// a file around each fault, so the code and font pages a first open brings in depend on the
/// tests run before it and on what the page cache holds).
fn anon_kb(d: &Daemon) -> u64 {
    let t = std::fs::read_to_string(format!("/proc/{}/smaps", d.pid())).unwrap();
    let (mut pool, mut anon) = (false, 0);
    for line in t.lines() {
        if let Some(rest) = line.strip_prefix("Anonymous:") {
            if !pool {
                anon += rest.trim().trim_end_matches("kB").trim().parse::<u64>().unwrap_or(0);
            }
        } else if line.split_whitespace().next().is_some_and(|r| r.contains('-') && !r.ends_with(':')) {
            pool = line.contains("/memfd:");
        }
    }
    anon
}

/// PSS in KB by mapping from /proc/<pid>/smaps, keyed "<range> <perms> <name>", for `smaps_moved`.
fn smaps_by_mapping(d: &Daemon) -> std::collections::BTreeMap<String, u64> {
    let t = std::fs::read_to_string(format!("/proc/{}/smaps", d.pid())).unwrap();
    let (mut map, mut key) = (std::collections::BTreeMap::new(), String::new());
    for line in t.lines() {
        if let Some(rest) = line.strip_prefix("Pss:") {
            let kb: u64 = rest.trim().trim_end_matches("kB").trim().parse().unwrap_or(0);
            *map.entry(key.clone()).or_insert(0) += kb;
        } else if line.split_whitespace().next().is_some_and(|r| r.contains('-') && !r.ends_with(':')) {
            let mut w = line.split_whitespace();
            let (range, perms) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
            let name = w.nth(3).unwrap_or("[anon]");
            key = format!("{range} {perms} {name}");
        }
    }
    map
}

/// PSS in KB by mapping name and permissions ("name perms: KB"), the address ranges dropped so two
/// builds compare line by line; printed for the report (which file carries a start-up delta), never asserted.
fn smaps_by_name(d: &Daemon) -> String {
    let mut by_name = std::collections::BTreeMap::<String, u64>::new();
    for (key, kb) in smaps_by_mapping(d) {
        let mut w = key.splitn(3, ' ');
        let (_, perms, name) = (w.next(), w.next().unwrap_or(""), w.next().unwrap_or("[anon]"));
        *by_name.entry(format!("{name} {perms}")).or_insert(0) += kb;
    }
    by_name.into_iter().filter(|(_, kb)| *kb > 0).map(|(k, kb)| format!("{k}: {kb}")).collect::<Vec<_>>().join("\n  ")
}

/// The mappings whose PSS moved by 8 KB or more between two `smaps_by_mapping` readings, with the
/// kind of each (binary code r-x, binary data, font file, heap, stack, memfd/shm pool, other anon
/// = thread arenas and the rest), for the report; printed, never asserted.
fn smaps_moved(from: &std::collections::BTreeMap<String, u64>, to: &std::collections::BTreeMap<String, u64>) -> String {
    let mut out = Vec::new();
    let keys: std::collections::BTreeSet<&String> = from.keys().chain(to.keys()).collect();
    for k in keys {
        let (before, after) = (from.get(k).copied().unwrap_or(0), to.get(k).copied().unwrap_or(0));
        let delta = after as i64 - before as i64;
        if delta.abs() >= 8 {
            let l = k.to_lowercase();
            let perms = k.split_whitespace().nth(1).unwrap_or("");
            let kind = if [".ttf", ".otf", ".ttc"].iter().any(|e| l.contains(e)) {
                "font"
            } else if l.contains("alpheus-demon") || l.contains("/memory-") || l.contains("deps/") {
                if perms.contains('x') { "binary code" } else { "binary data" }
            } else if l.contains("[heap]") {
                "main heap"
            } else if l.contains("[stack") {
                "stack"
            } else if l.contains("memfd") || l.contains("shm") || l.contains("wl_shm") {
                "shm pool"
            } else if l.contains(".so") {
                "library"
            } else {
                "anon (thread arenas, other)"
            };
            out.push(format!("{kind} {} {before}->{after} ({delta:+})", k.split_whitespace().next().unwrap_or("")));
        }
    }
    out.join("; ")
}

/// A click on the power button, then the line it waits for (`n` of them so far).
fn power_click(sway: &Sway, d: &Daemon, line: &str, n: usize) {
    sway.click(POWER_BUTTON.0, POWER_BUTTON.1, "button1");
    assert!(d.wait_for_count(line, n, DELAY), "{line} ×{n}: {:?}", d.log());
}

/// Waits until the third row (Power off) asks: its text is painted in the theme's warn (the default
/// catppuccin, dark without a portal), which no other state of the menu uses. Proves the question
/// was asked, so the rest below measures a menu closed with its question pending.
fn power_asking(sway: &Sway, d: &Daemon) {
    let w = preset("catppuccin").unwrap().dark.warn;
    let warn = [w.0, w.1, w.2];
    let asking =
        |s: &common::Ppm| (73..95).flat_map(|y| (14..140).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(warn)).count() > 5;
    assert!(sway.wait_for_screen("HEADLESS-1", asking), "the question shown in warn: {:?}", d.log());
}

/// PSS without the module, with it at rest, the menu open, closed, and after 20
/// more open/close cycles; each bound against this run's own baseline.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn power_menu_pss_idle_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("power-cost");
    let base = {
        let (_sway, _hypr, d) = start("power-cost-a", 1, &bus, None, Some(NO_POWER_BAR), PwDump::Silent);
        std::thread::sleep(TRAY_SETTLE);
        eprintln!("power base smaps (KB): {}", smaps_breakdown(&d));
        d.pss_kb()
    };
    let (sway, _hypr, d) = start("power-cost-b", 1, &bus, None, Some(POWER_BAR), PwDump::Silent);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    eprintln!("power idle smaps (KB): {}", smaps_breakdown(&d));
    power_click(&sway, &d, "power menu shown", 1);
    std::thread::sleep(Duration::from_secs(1)); // configured and painted
    let open = d.pss_kb();
    power_click(&sway, &d, "popup closed", 1);
    std::thread::sleep(TRAY_SETTLE);
    let closed = d.pss_kb();
    for n in 2..=21 {
        power_click(&sway, &d, "power menu shown", n);
        std::thread::sleep(Duration::from_millis(300)); // mapped: a press in the gap lands on no surface
        power_click(&sway, &d, "popup closed", n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let cycled = d.pss_kb();
    let (module_cost, menu_cost) = (idle.saturating_sub(base), open.saturating_sub(idle));
    eprintln!(
        "power PSS (KB): {base} without the module, {idle} with it at rest (module cost {module_cost}), \
         {open} open (menu cost {menu_cost}), {closed} closed, {cycled} after 20 more cycles"
    );
    assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB — report it, never raise");
    assert!(module_cost <= 384, "the button at rest costs {module_cost} KB: a one-cell segment, nothing resident (192–196 KB measured)");
    assert!(menu_cost <= 1024, "the open menu costs {menu_cost} KB (its pool, two buffers, the first open's warm-up: ≤ 1 MB)");
    assert!(closed <= idle + 512, "closed {closed} KB vs {idle} KB: more than the first open's code and font pages");
    assert!(cycled <= closed + 128, "cycled {cycled} KB vs {closed} KB closed: 20 cycles must keep nothing");
}

/// Once the menu closed — once with its question pending, then once after a countdown cancelled
/// by Escape — no timer, no wake-up, no spin.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn at_rest_no_wakeups_after_the_power_menu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("power-rest");
    let (sway, _hypr, d) = start("power-rest", 1, &bus, None, Some(POWER_COUNTDOWN_BAR), PwDump::Silent);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    for n in 1..=3 {
        power_click(&sway, &d, "power menu shown", n);
        std::thread::sleep(Duration::from_millis(300));
        power_click(&sway, &d, "popup closed", n);
    }
    assert_eq!(d.count("popup closed"), 3, "three plain cycles: {:?}", d.log());
    const REST: Duration = Duration::from_secs(10);
    // Before the question: its 3 s deadline must fall inside the rest window, never in a wait for the minute.
    away_from_the_minute(REST + Duration::from_secs(5));
    power_click(&sway, &d, "power menu shown", 4);
    std::thread::sleep(Duration::from_millis(300)); // mapped: a press in the gap lands on no surface
    sway.click(POWER_OFF_ROW.0, POWER_OFF_ROW.1, "button1"); // the question asked, by the mouse alone
    power_asking(&sway, &d); // a click before the map would dismiss the menu and ask nothing
    power_click(&sway, &d, "popup closed", 4);
    // A countdown, cancelled by Escape: its one-second timer must go with it, and the menu too.
    power_click(&sway, &d, "power menu shown", 5);
    std::thread::sleep(Duration::from_millis(300));
    sway.click(ROW_ONE.0, ROW_ONE.1, "button1"); // Row one counts down at once
    assert!(d.wait_for("power: countdown entry 1", DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("power: countdown cancelled", DELAY), "{:?}", d.log());
    power_click(&sway, &d, "popup closed", 5);
    assert_eq!(d.count("power: entry 1"), 0, "the cancelled row never ran: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // wtype's virtual keyboard going settles (one late wake-up)
    assert_eq!(d.count("power menu shown"), 5, "{:?}", d.log());
    assert_eq!(d.count("popup closed (outside click)"), 5, "the closes are the button's own second click: {:?}", d.log());
    assert_eq!(d.count("popup closed (dismissed)"), 0, "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(300));
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the power menu");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after the power menu (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s: the question's and the countdown's timer went with the menu");
    assert!(delta <= 8, "{delta} wake-ups in 10 s");
}

/// The most loop-thread wake-ups over a 5 s countdown: two a second, each tick's own and the
/// compositor's reply to the repaint it asks (its buffer release), plus the end's. 11 measured
/// in each of three runs (2026-11-27, release); a timer armed every 100 ms gave 56.
const COUNTDOWN_WAKEUPS_MAX: u64 = 12;

/// A 5 s countdown left to run: the loop thread wakes once a second for it (its tick, and the
/// compositor's reply to the repaint), never more, and the row runs at its end.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn power_countdown_wakes_once_a_second() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("power-count");
    let (sway, _hypr, d) = start("power-count", 1, &bus, None, Some(POWER_COUNTDOWN_BAR), PwDump::Silent);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    away_from_the_minute(Duration::from_secs(15)); // no clock tick inside the window
    power_click(&sway, &d, "power menu shown", 1);
    std::thread::sleep(Duration::from_secs(1)); // configured and painted
    sway.click(ROW_ONE.0, ROW_ONE.1, "button1");
    assert!(d.wait_for("power: countdown entry 1", DELAY), "{:?}", d.log());
    let (before, ticks, began) = (d.main_thread_wakeups(), d.main_thread_cpu_ticks(), Instant::now());
    assert!(d.wait_for("popup closed (activated)", Duration::from_secs(10)), "{:?}", d.log());
    let (wakeups, took) = (d.main_thread_wakeups().saturating_sub(before), began.elapsed());
    assert_no_spin(d.main_thread_cpu_ticks().saturating_sub(ticks), took, "the countdown");
    eprintln!("loop-thread wake-ups over a 5 s countdown: {wakeups} in {took:?}");
    assert!(d.wait_for("power: entry 1", DELAY), "the row ran at its end: {:?}", d.log());
    assert!(took >= Duration::from_millis(4500), "ran after {took:?}, before its 5 s");
    assert!(wakeups <= COUNTDOWN_WAKEUPS_MAX, "{wakeups} loop-thread wake-ups over a 5 s countdown");
}

const TIMER_BAR: &str = "modules = [\"workspaces\", \"timer\", \"clock\"]\n";
/// The chip alone before the clock, so it sits at cell 1 (the headless tests' `TIMER_AT`).
const TIMER_CHIP_FIRST_BAR: &str = "modules = [\"timer\", \"clock\"]\n";
const TIMER_CHIP: (u32, u32) = (12, 10);
/// `TIMER_BAR` with a harmless `[quick] poweroff` (a daemon on the default would run the real one).
const TIMER_POWEROFF_BAR: &str = "modules = [\"workspaces\", \"timer\", \"clock\"]\n[quick]\npoweroff = [\"true\"]\n";
const NO_TIMER_BAR: &str = "modules = [\"workspaces\", \"clock\"]\n";

/// One `alpheus-launch --timer <verb>` on the socket (no key is ever pressed: SCTK's repeat timer,
/// armed by a key press, fires once ~0.6 s later and would be an unrelated wake-up).
fn timer(sway: &Sway, verb: TimerVerb) {
    assert_eq!(launcher(sway, &Request::Timer(verb)), Reply::Done);
}

/// One popup cycle by the verb: open, then (past the verb's own debounce) close; the n-th of each.
fn timer_popup_cycle(sway: &Sway, d: &Daemon, n: usize) {
    timer(sway, TimerVerb::Popup);
    assert!(d.wait_for_count("timer shown", n, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE);
    timer(sway, TimerVerb::Popup);
    assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
}

/// The idle chip costs next to nothing, a running countdown nothing more, and the
/// popup keeps nothing once closed (the first open's file-backed warm-up aside, which is printed).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn timer_pss_idle_running_and_popup() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("timer-cost");
    let without = {
        let (_sway, _hypr, d) = start("timer-cost-a", 1, &bus, None, Some(NO_TIMER_BAR), PwDump::Silent);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let (sway, _hypr, d) = start("timer-cost-b", 1, &bus, None, Some(TIMER_BAR), PwDump::Silent);
    std::thread::sleep(TRAY_SETTLE);
    let (idle, idle_shm) = d.pss_and_shm_kb();
    let idle_anon = d.anon_kb();
    timer(&sway, TimerVerb::Start(1800));
    assert!(d.wait_for("timer: countdown started (30 min)", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let (running, running_shm) = d.pss_and_shm_kb();
    let running_anon = d.anon_kb();
    timer_popup_cycle(&sway, &d, 1); // the warm-up
    std::thread::sleep(TRAY_SETTLE);
    let (closed, closed_shm) = d.pss_and_shm_kb();
    let closed_anon = d.anon_kb();
    for n in 2..=21 {
        timer_popup_cycle(&sway, &d, n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let (cycled, cycled_shm) = d.pss_and_shm_kb();
    let cycled_anon = d.anon_kb();
    let (idle_own, running_own, closed_own, cycled_own) =
        (idle - idle_shm, running - running_shm, closed - closed_shm, cycled - cycled_shm);
    eprintln!(
        "timer PSS (KB): {without} without the module, {idle} with the idle chip (module cost {}), {running} running, {closed} \
         popup closed once, {cycled} after 20 more cycles; without the shm pools: {idle_own} idle, {running_own} running, \
         {closed_own} closed, {cycled_own} cycled; the pools: {idle_shm}, {running_shm}, {closed_shm}, {cycled_shm}; \
         anonymous: {idle_anon} idle, {running_anon} running, {closed_anon} closed, {cycled_anon} cycled",
        idle.saturating_sub(without)
    );
    assert!(cycled < STARTUP_MAX_KB, "{cycled} KB >= 15 MB — report it, never raise");
    assert!(idle <= without + 256, "the idle chip costs {} KB: a glyph and a cell, nothing resident", idle.saturating_sub(without));
    // Anonymous memory only: the heap and stacks the daemon keeps. PSS also counts file pages (the
    // first open's code and font warm-up) and the shm pools, which move with the compositor.
    assert!(
        running_anon <= idle_anon + 64,
        "running {running_anon} KB anonymous vs {idle_anon} KB idle: a countdown keeps nothing but its state"
    );
    assert!(cycled_anon <= closed_anon + 64, "cycled {cycled_anon} KB anonymous vs {closed_anon} KB closed: 20 cycles must keep nothing");
}

/// Idle, then started and paused, the loop sleeps: no timer, no wake-up, no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_the_timer_idle_or_paused() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("timer-rest");
    let (sway, _hypr, d) = start("timer-rest", 1, &bus, None, Some(TIMER_BAR), PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    const REST: Duration = Duration::from_secs(5);
    let window = |what: &str| {
        away_from_the_minute(REST);
        let (before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(d.cpu_ticks() - ticks, REST, what);
        let delta = d.main_thread_wakeups().saturating_sub(before);
        eprintln!("loop-thread wake-ups at rest, {what} (5 s): {delta}");
        assert_eq!(delta, 0, "{delta} loop-thread wake-ups in 5 s, {what}: {:?}", d.log());
    };
    window("the timer idle");
    timer(&sway, TimerVerb::Start(1800));
    assert!(d.wait_for("timer: countdown started (30 min)", DELAY), "{:?}", d.log());
    timer(&sway, TimerVerb::Pause);
    assert!(d.wait_for("timer: paused", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    window("the timer paused");
}

/// A scheduled shutdown arms one deadline at its next chip minute: the loop sleeps in between (no
/// wake-up in a 5 s window away from both the clock's minute and the chip's own), and over a minute
/// it wakes about once for the chip and once for the clock, never each second. The window starts
/// within seconds of the verb, so the chip's first change (a minute after it) falls outside.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_a_shutdown_scheduled() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("shutdown-rest");
    let (sway, _hypr, d) = start("shutdown-rest", 1, &bus, None, Some(TIMER_POWEROFF_BAR), PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    const REST: Duration = Duration::from_secs(5);
    // The verb, a second to settle and the window: ten seconds clear of the clock's tick, and the
    // chip's first change comes a full minute after the verb.
    away_from_the_minute(Duration::from_secs(10));
    timer(&sway, TimerVerb::Shutdown(10_800));
    assert!(d.wait_for("timer: shutdown scheduled (180 min)", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    let (before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "a shutdown scheduled");
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups with a shutdown scheduled (5 s): {delta}");
    assert_eq!(delta, 0, "{delta} loop-thread wake-ups in 5 s with a shutdown scheduled: {:?}", d.log());
    // Over a minute: the chip's change and the clock's tick, a few at most.
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(65));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups with a shutdown scheduled (65 s): {delta}");
    assert!(delta <= 6, "{delta} loop-thread wake-ups in 65 s: the shutdown ticks faster than the minute: {:?}", d.log());
    timer(&sway, TimerVerb::ShutdownCancel);
    assert!(d.wait_for("timer: shutdown cancelled", DELAY), "{:?}", d.log());
}

/// The warning's minute looks at the lock every 5 s (twelve a minute at most), and only that
/// minute: a few more wake-ups than the chip's minute, never one a second, and none once the
/// shutdown is cancelled. `[quick] poweroff` is `true`, and the shutdown is cancelled well before its
/// minute ends: nothing real is ever powered off.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_warning_minute_samples_the_lock_every_five_seconds_then_rests() {
    require_release(cfg!(debug_assertions));
    const BAR: &str = "modules = [\"workspaces\", \"timer\", \"clock\"]\n[quick]\npoweroff = [\"true\"]\n";
    let bus = PrivateBus::start("shutdown-warning");
    let (sway, _hypr, d) = start("shutdown-warning", 1, &bus, None, Some(BAR), PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    timer(&sway, TimerVerb::Shutdown(2));
    assert!(d.wait_for("timer: shutdown warning", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(30));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups in 30 s of the warning's minute: {delta}");
    // Six looks, the clock's tick, slack; a one-second tick would read 30.
    assert!((3..=12).contains(&delta), "{delta} loop-thread wake-ups in 30 s of the warning's minute: {:?}", d.log());
    timer(&sway, TimerVerb::ShutdownCancel);
    assert!(d.wait_for("timer: shutdown cancelled", DELAY), "{:?}", d.log());
    assert_eq!(d.count("timer: shutdown power off"), 0, "{:?}", d.log());
    // Away from the clock's tick: nothing wakes once there is no shutdown.
    away_from_the_minute(Duration::from_secs(10));
    std::thread::sleep(Duration::from_secs(1));
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups after the cancel (5 s): {delta}");
    assert_eq!(delta, 0, "{delta} loop-thread wake-ups at rest after the warning's minute: {:?}", d.log());
}

/// A running countdown wakes the loop about once a minute (the chip's change), the
/// clock's own tick aside, never each second.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn timer_running_wakes_about_once_a_minute() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("timer-minute");
    let (sway, _hypr, d) = start("timer-minute", 1, &bus, None, Some(TIMER_BAR), PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    timer(&sway, TimerVerb::Start(1800));
    assert!(d.wait_for("timer: countdown started (30 min)", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(65));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups with a countdown running (65 s): {delta}");
    // The chip's 1-2, the clock's 1-2, slack; a one-second tick would read about 65.
    assert!(delta <= 6, "{delta} loop-thread wake-ups in 65 s: the countdown ticks faster than the minute: {:?}", d.log());
}

/// The popup ticks each second only while open; closed (by the
/// verb), the loop is back to the minute at once. The windows stay within 60 s of the start, so the
/// chip's own minute boundary (not aligned with the wall minute) never falls inside.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn timer_popup_ticks_each_second_only_while_open() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("timer-tick");
    let (sway, _hypr, d) = start("timer-tick", 1, &bus, None, Some(TIMER_CHIP_FIRST_BAR), PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    // The whole test (about 15 s) between two minute turns: the clock's redraw is a wake-up of its own.
    away_from_the_minute(Duration::from_secs(25));
    timer(&sway, TimerVerb::Start(1800));
    assert!(d.wait_for("timer: countdown started (30 min)", DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE);
    sway.click(TIMER_CHIP.0, TIMER_CHIP.1, "button1");
    assert!(d.wait_for("timer shown", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // configured and painted
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(5));
    let open = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups with the popup open on a running countdown (5 s): {open}");
    // Two per repaint, traced: the one-second tick, then the compositor's release of the previous
    // buffer on the socket (not one a second).
    assert!((8..=12).contains(&open), "open: two wake-ups per repaint (the tick and the buffer release), {open} in 5 s: {:?}", d.log());
    // Closed by a second click on the chip, not by the verb (whose own close sends the buffer
    // destroys and the keyboard release: the round trip's replies are wake-ups of their own) nor by
    // Escape (SCTK's repeat timer).
    sway.click(TIMER_CHIP.0, TIMER_CHIP.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "{:?}", d.log());
    // A barrier: a verb with nothing to act on is answered once the loop has handled everything
    // the close queued before it, so the window starts after the close's own replies.
    timer(&sway, TimerVerb::Resume);
    assert!(d.wait_for("timer: nothing to resume", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(100)); // the verb's own hang-up
    // The window starts right after the close: a one-second timer left armed by it would show.
    let (before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the loop after the timer popup");
    let closed = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop-thread wake-ups right after the close (5 s): {closed}");
    assert_eq!(closed, 0, "closed: no second tick, {closed} wake-ups in 5 s: {:?}", d.log());
}

// The suite's other scenarios, by theme, one file each (declared here: below the macros they use).
// The guardrail `a_test_that_schedules_a_shutdown_configures_a_harmless_poweroff` scans this file and
// the modules too; only `TIMER_POWEROFF_BAR` must stay here (`the_poweroff_bar_is_harmless` reads only this root).
#[path = "memory/backends.rs"]
mod backends;
#[path = "memory/bar_modules.rs"]
mod bar_modules;
#[path = "memory/failed_clip.rs"]
mod failed_clip;
#[path = "memory/quick.rs"]
mod quick;
#[path = "memory/res_priv_disp.rs"]
mod res_priv_disp;
#[path = "memory/shield_kill.rs"]
mod shield_kill;
#[path = "memory/small_features.rs"]
mod small_features;
#[path = "memory/startup_tray.rs"]
mod startup_tray;
#[path = "memory/tools.rs"]
mod tools;
#[path = "memory/wallpaper.rs"]
mod wallpaper;
