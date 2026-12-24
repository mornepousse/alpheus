//! The daemon on a real headless Wayland compositor: one bar per output,
//! hot plugging, clean shutdown, only one daemon, and the launcher end to
//! end. Requires headless sway and wtype (`nix develop`):
//! `cargo test -p alpheus-daemon --test headless_session -- --ignored --test-threads=1`.
//!
//! One module per feature in `headless_session/` (declared with `#[path]`: a plain `mod x;` would be
//! `tests/x.rs`, a test target of its own), the helpers more than one uses in `shared.rs`. This root
//! keeps the lifecycle tests, the power menu and the shutdown tests; the guardrail
//! `a_test_that_schedules_a_shutdown_configures_a_harmless_poweroff` scans this file and the modules.

#[path = "headless_session/auto.rs"]
mod auto;
#[path = "headless_session/bar_shapes.rs"]
mod bar_shapes;
#[path = "headless_session/bluetooth.rs"]
mod bluetooth;
#[path = "headless_session/captures.rs"]
mod captures;
#[path = "headless_session/center.rs"]
mod center;
#[path = "headless_session/clipboard.rs"]
mod clipboard;
mod common;
#[path = "headless_session/displays_hooks.rs"]
mod displays_hooks;
#[path = "headless_session/failed_units.rs"]
mod failed_units;
#[path = "headless_session/harness.rs"]
mod harness;
#[path = "headless_session/launcher.rs"]
mod launcher;
#[path = "headless_session/media.rs"]
mod media;
#[path = "headless_session/menus.rs"]
mod menus;
#[path = "headless_session/notes.rs"]
mod notes;
#[path = "headless_session/notes_tabs.rs"]
mod notes_tabs;
#[path = "headless_session/notifications.rs"]
mod notifications;
#[path = "headless_session/osd.rs"]
mod osd;
#[path = "headless_session/quick.rs"]
mod quick;
#[path = "headless_session/resources_privacy.rs"]
mod resources_privacy;
#[path = "headless_session/shared.rs"]
mod shared;
#[path = "headless_session/shield.rs"]
mod shield;
#[path = "headless_session/site_shots.rs"]
mod site_shots;
#[path = "headless_session/sources_and_backends.rs"]
mod sources_and_backends;
#[path = "headless_session/theme.rs"]
mod theme;
#[path = "headless_session/timer.rs"]
mod timer;
#[path = "headless_session/tools.rs"]
mod tools;
#[path = "headless_session/tray.rs"]
mod tray;
#[path = "headless_session/wallpaper.rs"]
mod wallpaper;
use shared::*;

use alpheus_common::displays::active::Active;
use alpheus_common::displays::mode::Mode;
use alpheus_common::displays::scale::Scale;
use alpheus_common::displays::step::Step;
use alpheus_common::displays::wire::status::Status;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use alpheus_common::displays::wire::trial_state::TrialState;
use alpheus_common::displays::wire::{self, Snapshot};
use alpheus_common::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_common::launcher_ipc::encode::encode_request;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::socket::socket_path;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::theme::presets::preset;
use alpheus_common::theme::rgb::Rgb;
use alpheus_launch::client::run::run;
use alpheus_launch::{EXIT_CANCELLED, EXIT_ERROR, EXIT_OK, EXIT_UNREACHABLE};
use alpheus_quick::panel::quick::{BAR, BAR_START};
use common::bluez::{FakeBluez, device_path};
use common::displays::{displays, output, outputs_snapshot, snapshot_until};
use common::fake_mango::FakeMango;
use common::mpris::{FakePlayer, Spec as PlayerSpec, text};
use common::notify::{FakeClient, FakeMako, Heard, Hint, NAME as NOTIFICATIONS, Note};
use common::portal::FakePortal;
use common::shield::{shield_record, shield_stub};
use common::sni::{Entry, FakeItem, FakeMenu, Spec, Value};
use common::sway_client::{TestWindow, con_id};
use common::{
    AG06_SINK, AG06_SOURCE, Backend, Daemon, DaemonOptions, FAKE_RUN_MARKER, FakeAp, FakeHyprland, FakeNetworkManager, GroupChild,
    NmChange, Peer, Ppm, PrivateBus, PwDump, SIGNATURE, SPEAKER_SINK, Sway, TempDir, UUID_HOME, UUID_NEW, Workstation, assert_no_spin,
    binary_knows, capture_delta, capture_gone, daemon_binary, default_sink_delta, fake_argv_recorder, fake_env_recorder, fake_program,
    fake_pw_dump_in, fake_recorder, fake_source, fake_stdin_recorder, harness_bar_toml, launcher, process_alive, pw_dump_send, recorded,
    recorded_argv, recorded_stdin, start_daemon, start_daemon_with, volume_delta, wait_for_pid_file, wait_until_executable, wl_copy,
    wl_paste, write_atomically, wtype, wtype_spawn,
};
use common::{FakePowerProfiles, FakeSystemd, FakeVpn, OUTPUT_SIZE, vpn_uuid};
use dbus::arg::{PropMap, RefArg, Variant};
use std::cell::Cell;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const DELAY: Duration = Duration::from_secs(10);

/// Waits (2 s at most) for the fake pw-dump `pid` to end.
fn dies_within_2_s(pid: i32) {
    let t = Instant::now();
    while process_alive(pid) {
        assert!(t.elapsed() < Duration::from_secs(2), "pw-dump {pid} survived the daemon");
        thread::sleep(Duration::from_millis(20));
    }
}

/// A base build (`ALPHEUS_TEST_BASE_CONFIG=1`) gets no `[displays]`, which it would reject; the
/// privacy roots stay on empty directories either way, and the quick panel's hardware folders
/// whenever the binary under test knows their keys.
#[test]
fn the_harness_leaves_displays_out_for_a_base_build() {
    let runtime = Path::new("/run/test");
    for base in [false, true] {
        let text = harness_bar_toml("modules = [\"clock\"]\n", runtime, base);
        assert!(text.contains("dev_dir = \"/run/test/privacy-dev\"") && text.contains("proc_dir = \"/run/test/privacy-proc\""), "{text}");
        assert_eq!(text.contains("[displays]"), !base, "{text}");
        assert_eq!(
            text.contains("proc_dir = \"/run/test/timer-proc\""),
            !base,
            "the shutdown's lock lookup never reads the machine's /proc: {text}"
        );
        // In base mode too: the binary under test here is this build's, which knows both keys.
        assert!(
            text.contains("kbd_backlight_dir = \"/run/test/quick-leds\""),
            "the keyboard backlight row never reads the machine's /sys/class/leds (base {base}): {text}"
        );
        assert!(
            text.contains("rfkill_dir = \"/run/test/quick-rfkill\""),
            "the airplane mode row never reads the machine's /sys/class/rfkill (base {base}): {text}"
        );
        assert!(alpheus_config::bar::bar_config::BarConfig::from_text(&text).is_ok(), "{text}");
    }
    let own = harness_bar_toml("[displays]\ndrm_dir = \"/x\"\n", runtime, false);
    assert_eq!(own.matches("drm_dir").count(), 1, "the test's own table is kept: {own}");
    let own = harness_bar_toml("[quick]\nkbd_backlight_dir = \"/y\"\nrfkill_dir = \"/z\"\n", runtime, false);
    assert_eq!(own.matches("kbd_backlight_dir").count(), 1, "the test's own directory is kept: {own}");
    assert_eq!(own.matches("rfkill_dir").count(), 1, "the test's own directory is kept: {own}");
    assert!(alpheus_config::bar::bar_config::BarConfig::from_text(&own).is_ok(), "{own}");
    // A base binary without the keys gets neither (it would reject the file); this build has both.
    let before = std::env::temp_dir().join(format!("alpheus-{}-base-binary", std::process::id()));
    std::fs::write(&before, b"\x7fELF kbd_backlight rfkill").unwrap();
    assert!(!binary_knows(&before, "kbd_backlight_dir") && !binary_knows(&before, "rfkill_dir"));
    let _ = std::fs::remove_file(&before);
    assert!(binary_knows(&daemon_binary(), "kbd_backlight_dir") && binary_knows(&daemon_binary(), "rfkill_dir"));
}

/// The harness fails a test whose daemon rejected bar.toml, instead of running it on defaults.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_rejected_bar_toml_fails_the_harness() {
    let sway = Sway::start("rejected", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some("[nonsense]\n"), ..DaemonOptions::default() })
    }));
    assert!(started.is_err(), "the harness took a daemon running on defaults");
    let d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn one_bar_per_output_and_hot_plugging() {
    let sway = Sway::start("outputs", 3);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    for s in ["HEADLESS-1", "HEADLESS-2", "HEADLESS-3"] {
        assert!(d.wait_for(&format!("bar placed on {s}"), DELAY), "{s}: {:?}", d.log());
    }
    sway.command("output HEADLESS-2 disable"); // screen unplugged (dock yanked out)
    assert!(d.wait_for("bar removed from HEADLESS-2", DELAY), "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(500)), None, "the daemon survives unplugging");
    sway.command("output HEADLESS-2 enable");
    let placed = || d.log().iter().filter(|l| l.contains("bar placed on HEADLESS-2")).count();
    let t = Instant::now();
    while placed() < 2 && t.elapsed() < DELAY {
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(placed(), 2, "the bar comes back with the screen: {:?}", d.log());
    sway.command("create_output");
    assert!(d.wait_for("bar placed on HEADLESS-4", DELAY), "screen added: {:?}", d.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn clean_shutdown_on_sigterm_and_lock_released() {
    let sway = Sway::start("shutdown", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(1500)), Some(0), "clean exit, code 0: {:?}", d.log());
    assert!(d.wait_for("shutdown", Duration::from_millis(500)));
    let d2 = start_daemon(&sway);
    assert!(d2.wait_for("bar placed on HEADLESS-1", DELAY), "the lock was released: {:?}", d2.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn compositor_crash_is_an_end_of_session_exit_code_0() {
    // Decided and verified by hand (recorded 2026-10-04): killing
    // sway with a SIGKILL closes the daemon's Wayland connection with EPIPE
    // ("Broken pipe (os error 32)"), exactly what a clean disconnect would
    // also produce (end of session, compositor restart).
    // Nothing, on the client side, tells the two apart. The daemon never
    // reconnects on its own in either case (it's the session that
    // relaunches it, from the compositor's startup): treating them the
    // same way (code 0, end_of_session) keeps an external supervisor from
    // wrongly reading an ordinary end of session as a sign of failure.
    let mut sway = Sway::start("compositor-crash", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    sway.kill();
    let code = d.exit(DELAY);
    assert_eq!(code, Some(0), "connection cut (EPIPE/ECONNRESET): end of session, code 0 ({:?})", d.log());
    assert!(d.wait_for("end of session", Duration::from_millis(500)), "{:?}", d.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn only_one_daemon_at_a_time() {
    let sway = Sway::start("unique", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d1 = start_daemon(&sway);
    assert!(d1.wait_for("bar placed on HEADLESS-1", DELAY));
    let mut d2 = start_daemon(&sway);
    assert_eq!(d2.exit(DELAY), Some(1));
    assert!(d2.wait_for("already running", Duration::from_secs(1)), "{:?}", d2.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn pw_dump_dies_with_the_daemon() {
    let sway = Sway::start("pw-dump", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    let pid = wait_for_pid_file(&sway.runtime.join("pw-dump.pid"), DELAY);
    assert!(process_alive(pid), "the fake pw-dump runs: {:?}", d.log());
    // SIGKILL: no Drop runs in the daemon; only PR_SET_PDEATHSIG is left.
    d.signal(libc::SIGKILL);
    let _ = d.child.wait();
    dies_within_2_s(pid);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn pw_dump_ends_with_a_clean_shutdown() {
    let sway = Sway::start("pw-dump-term", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let pid = wait_for_pid_file(&sway.runtime.join("pw-dump.pid"), DELAY);
    // SIGTERM: the clean path, within the daemon's grace period (1 s, see
    // clean_shutdown_on_sigterm…); the sound thread ends with the process,
    // and PDEATHSIG takes pw-dump along.
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(1500)), Some(0), "clean exit, code 0: {:?}", d.log());
    dies_within_2_s(pid);
}

/// The daemon reads the system bus where `DBUS_SYSTEM_BUS_ADDRESS` points
/// (libdbus reads it): pointing at a path where nothing listens (the
/// harness's default), the D-Bus source is down — had it fallen back to the
/// machine's /run/dbus/system_bus_socket, it would be up; pointing at a
/// private bus serving the recorded workstation, it is up.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_system_bus_address_is_honoured() {
    let sway = Sway::start("bus-nowhere", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon(&sway);
    assert!(d.wait_for("D-Bus source down", DELAY), "no bus where the address points: {:?}", d.log());
    let bus = PrivateBus::start("bus-address");
    let _workstation = Workstation::serve(&bus);
    let sway2 = Sway::start("bus-private", 1);
    let _hypr2 = FakeHyprland::start(&sway2.runtime, SIGNATURE);
    let d2 = start_daemon_with(&sway2, &DaemonOptions { system_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d2.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d2.log());
    // A bounded poll, not a flat sleep:
    // fails as soon as "source down" shows up, rather than only finding out
    // after waiting out a fixed delay.
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(3) {
        assert!(d2.log().iter().all(|l| !l.contains("source down")), "the private bus reached: {:?}", d2.log());
        thread::sleep(Duration::from_millis(50));
    }
}

const SHOWN: &str = "launcher shown on";
/// What a scan logs as it starts: its absence proves no scan ran only next to a control that logs it.
const SCAN_STARTED: &str = "launcher scan: started";

/// The disposable sway with `outputs` outputs and the fake Hyprland socket the daemon's backend reads.
fn compositor(name: &str, outputs: u32) -> (Sway, FakeHyprland) {
    let sway = Sway::start(name, outputs);
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    (sway, hypr)
}

/// `compositor` and the daemon started on `o` (what each test then waits for stays its own).
fn boot(name: &str, outputs: u32, o: &DaemonOptions) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr) = compositor(name, outputs);
    let d = start_daemon_with(&sway, o);
    (sway, hypr, d)
}

fn ready(d: &Daemon) {
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
}

fn desktop(name: &str, exec: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n")
}

fn wait_for_file(path: &Path, timeout: Duration) {
    let t = Instant::now();
    while !path.exists() {
        assert!(t.elapsed() < timeout, "{} never written", path.display());
        thread::sleep(Duration::from_millis(20));
    }
}

/// alpheus-launch's whole program (alpheus_launch::client::run::run) in a thread, as a
/// script runs it: (exit code, stdout, stderr).
fn script(sway: &Sway, args: &[&str], stdin: &str) -> thread::JoinHandle<(i32, String, String)> {
    let socket = socket_path(&sway.runtime);
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let input = stdin.as_bytes().to_vec();
    thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &socket, &mut input.as_slice(), &mut out, &mut err);
        (code, String::from_utf8_lossy(&out).into_owned(), String::from_utf8_lossy(&err).into_owned())
    })
}

/// The power button: the bar's only module, so cell 1 (≈ 8 to 16 px).
const POWER_AT: (u32, u32) = (12, 10);

/// The power menu's bar (catppuccin dark): the button alone, fake `alpheus-lock` and `systemctl`
/// recording their calls first on the daemon's PATH (the rest of it is coreutils only, checked to
/// hold neither: never the real ones), the default `[quick]` (lock, reboot, power off).
fn power_daemon(name: &str) -> (Sway, FakeHyprland, Daemon) {
    power_daemon_with(name, "modules = [\"power\"]\n", &["alpheus-lock", "systemctl"])
}

/// `power_daemon` with its own `bar.toml` and a fake recorder for each of `programs`.
fn power_daemon_with(name: &str, bar: &str, programs: &[&str]) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    for program in programs {
        fake_recorder(&sway, program);
    }
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300)); // configured and drawn
    (sway, hypr, d)
}

/// Waits until the power menu is on screen: its popup background (catppuccin dark) fills a good
/// part of the area under the button. "power menu shown" is logged when the popup is asked for,
/// before the configure and the first buffer; a key or click in that gap is lost.
fn power_drawn(sway: &Sway, d: &Daemon) {
    let bg = rgb(preset("catppuccin").unwrap().dark.popup_bg);
    let filled = |s: &Ppm| (29..60).flat_map(|y| (14..60).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(bg)).count() > 300;
    assert!(sway.wait_for_screen("HEADLESS-1", filled), "the power menu drawn: {:?}", d.log());
}

/// Waits until the third row (Power off) asks: its text is painted in the theme's warn, which no
/// other state of the menu uses. Proves the question was asked before a key that must cancel it.
fn power_asking(sway: &Sway, d: &Daemon) {
    let warn = rgb(preset("catppuccin").unwrap().dark.warn);
    let asking = |s: &Ppm| (73..95).flat_map(|y| (14..140).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(warn)).count() > 5;
    assert!(sway.wait_for_screen("HEADLESS-1", asking), "the question shown in warn: {:?}", d.log());
}

/// The power menu opened by a click on ⏻, and drawn (a key or click before the map is lost).
fn power_open(sway: &Sway, d: &Daemon, n: usize) {
    sway.click(POWER_AT.0, POWER_AT.1, "button1");
    assert!(d.wait_for_count("power menu shown (lock reboot poweroff)", n, DELAY), "{:?}", d.log());
    power_drawn(sway, d);
}

/// A click on ⏻ opens the menu (logout is empty by default) on Lock, its first row;
/// Enter runs it through the fake alpheus-lock; the menu closes.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_a_click_opens_the_menu_and_enter_locks() {
    let (sway, _hypr, d) = power_daemon("power-lock");
    power_open(&sway, &d, 1);
    keys(&sway, &["Return"]);
    assert!(wait_for_call(&sway, "alpheus-lock", "alpheus-lock "), "{:?} {:?}", recorded(&sway, "alpheus-lock"), d.log());
    assert!(d.wait_for("power: lock", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "systemctl").is_empty(), "nothing else ran");
}

/// Hovering selects and a left press activates: a click on the first row locks.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_a_click_on_a_row_runs_it() {
    let (sway, _hypr, d) = power_daemon("power-press");
    power_open(&sway, &d, 1);
    let (x, y) = popup_cell(0, 4, 0);
    sway.click(x, y, "button1");
    assert!(wait_for_call(&sway, "alpheus-lock", "alpheus-lock "), "{:?} {:?}", recorded(&sway, "alpheus-lock"), d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
}

/// ↓ ↓ select Power off (the last entry); Enter asks; a second Enter 0.8 s later
/// runs it (a margin of 0.4 s to the 0.4 s rule, which a loaded machine eats) through the fake systemctl.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_off_asks_then_a_second_enter_after_half_a_second_runs_it() {
    let (sway, _hypr, d) = power_daemon("power-off");
    power_open(&sway, &d, 1);
    assert!(
        wtype(&sway, &["-s", "300", "-k", "Down", "-s", "50", "-k", "Down", "-s", "100", "-k", "Return", "-s", "800", "-k", "Return"])
            .success()
    );
    assert!(wait_for_call(&sway, "systemctl", "systemctl poweroff"), "{:?} {:?}", recorded(&sway, "systemctl"), d.log());
    assert!(d.wait_for("power: power off", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
}

/// Two Enters 0.1 s apart never confirm (see "Reboot and power off ask first, and a second activation confirms from 0.4 s to 3 s" in `docs/decisions.md`). Nothing runs, the menu
/// stays open with its question; a third Enter, past 0.4 s and inside 3 s, runs it.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_two_enters_a_tenth_of_a_second_apart_run_nothing() {
    let (sway, _hypr, d) = power_daemon("power-double");
    power_open(&sway, &d, 1);
    assert!(
        wtype(&sway, &["-s", "300", "-k", "Down", "-s", "50", "-k", "Down", "-s", "100", "-k", "Return", "-s", "100", "-k", "Return"])
            .success()
    );
    thread::sleep(Duration::from_secs(1));
    assert!(recorded(&sway, "systemctl").is_empty(), "a double Enter never confirms: {:?}", d.log());
    assert_eq!(d.count("popup closed"), 0, "still open, still asking: {:?}", d.log());
    keys(&sway, &["Return"]); // ≈ 1.4 s after the question: it counts
    assert!(wait_for_call(&sway, "systemctl", "systemctl poweroff"), "{:?} {:?}", recorded(&sway, "systemctl"), d.log());
}

/// Escape closes the menu while the question is pending; nothing runs and
/// nothing wakes (the question's 3 s timer went with the menu); a second click on ⏻ closes it too.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_escape_closes_it_with_its_question_and_nothing_stays_awake() {
    let (sway, _hypr, d) = power_daemon("power-escape");
    power_open(&sway, &d, 1);
    away_from_the_minute(); // the 4 s window below must hold no minute turn (seconds 2 to 50 now)
    keys(&sway, &["Down", "Down", "Return"]);
    power_asking(&sway, &d);
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1)); // wtype's virtual keyboard going settles (one late wake-up)
    // The question was asked < 1 s ago: its 3 s deadline falls inside this window if its timer stayed.
    let (before, ticks) = (d.main_thread_wakeups(), d.main_thread_cpu_ticks());
    thread::sleep(Duration::from_secs(4));
    assert_no_spin(d.main_thread_cpu_ticks().saturating_sub(ticks), Duration::from_secs(4), "the loop thread");
    assert_eq!(d.main_thread_wakeups().saturating_sub(before), 0, "the question's timer went with the menu: {:?}", d.log());
    assert!(recorded(&sway, "systemctl").is_empty(), "Escape runs nothing");
    power_open(&sway, &d, 2);
    sway.click(POWER_AT.0, POWER_AT.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "a second click on ⏻ closes it: {:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("power menu shown"), 2, "closed, not reopened by the same click: {:?}", d.log());
}

/// `--power` opens the menu (Lock, Log out, Reboot, Power off, then one user row, the fifth); the
/// key `5` runs that row's `run` through its fake recorder on the daemon's private PATH, exactly
/// once, and the menu closes; no other row's command runs.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_a_digit_runs_a_user_row() {
    let sway = Sway::start("power-digit", 1);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    for program in ["alpheus-lock", "loginctl", "systemctl", "fake-quit"] {
        fake_recorder(&sway, program);
    }
    let bar = "modules = [\"power\"]\n[quick]\nlogout = [\"loginctl\", \"terminate-user\", \"u\"]\n\
               [[power.entry]]\nname = \"Quit\"\nrun = [\"fake-quit\", \"--now\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Power), Reply::Done);
    assert!(d.wait_for("power menu shown (lock logout reboot poweroff entry 1)", DELAY), "{:?}", d.log());
    power_verb_drawn(&sway, &d);
    keys(&sway, &["5"]);
    assert!(wait_for_call(&sway, "fake-quit", "fake-quit --now"), "{:?} {:?}", recorded(&sway, "fake-quit"), d.log());
    assert!(d.wait_for("power: entry 1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500)); // a second run would have landed by now
    assert_eq!(recorded(&sway, "fake-quit"), ["fake-quit --now"], "once: {:?}", d.log());
    assert!(
        recorded(&sway, "alpheus-lock").is_empty() && recorded(&sway, "loginctl").is_empty() && recorded(&sway, "systemctl").is_empty(),
        "nothing else ran"
    );
}

/// A bar with the ⏻ menu, Power off running the fake recorder `fake-off`, and a global countdown of
/// `secs` seconds.
fn power_countdown_bar(secs: u8) -> String {
    format!("modules = [\"power\"]\n[quick]\npoweroff = [\"fake-off\", \"now\"]\n[power]\ncountdown = {secs}\n")
}

/// Down, Down selects Power off, Enter asks, a second Enter 0.8 s later confirms: with a countdown, it starts.
fn power_off_confirmed(sway: &Sway, d: &Daemon) {
    assert!(
        wtype(sway, &["-s", "300", "-k", "Down", "-s", "50", "-k", "Down", "-s", "100", "-k", "Return", "-s", "800", "-k", "Return"])
            .success()
    );
    assert!(d.wait_for("power: countdown power off", DELAY), "{:?}", d.log());
}

/// A 3 s countdown on Power off, confirmed, then Escape a second in: the countdown is cancelled and
/// the menu stays open; 4 s later (past its end) nothing ran; a second Escape closes the menu.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_countdown_escape_runs_nothing() {
    let (sway, _hypr, d) =
        power_daemon_with("power-count-esc", &power_countdown_bar(3), &["alpheus-lock", "loginctl", "systemctl", "fake-off"]);
    power_open(&sway, &d, 1);
    power_off_confirmed(&sway, &d);
    thread::sleep(Duration::from_secs(1));
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("power: countdown cancelled", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(4));
    assert!(recorded(&sway, "fake-off").is_empty(), "Escape runs nothing: {:?}", d.log());
    assert_eq!(d.count("popup closed"), 0, "the first Escape only cancels: {:?}", d.log());
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "the second Escape closes: {:?}", d.log());
    assert!(recorded(&sway, "fake-off").is_empty() && recorded(&sway, "systemctl").is_empty(), "nothing ran");
}

/// A 2 s countdown on Power off, confirmed and left alone: Power off's command runs once, about 2 s
/// after the countdown began, and the menu closes.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_countdown_runs_at_its_end() {
    let (sway, _hypr, d) =
        power_daemon_with("power-count-end", &power_countdown_bar(2), &["alpheus-lock", "loginctl", "systemctl", "fake-off"]);
    power_open(&sway, &d, 1);
    power_off_confirmed(&sway, &d);
    let began = Instant::now();
    assert!(recorded(&sway, "fake-off").is_empty(), "not at once: {:?}", d.log());
    assert!(wait_for_call(&sway, "fake-off", "fake-off now"), "{:?} {:?}", recorded(&sway, "fake-off"), d.log());
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(1500), "ran {waited:?} after the countdown's line, before its 2 s: {:?}", d.log());
    assert!(d.wait_for("power: power off", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500)); // a second run would have landed by now
    assert_eq!(recorded(&sway, "fake-off"), ["fake-off now"], "once: {:?}", d.log());
    assert!(
        recorded(&sway, "systemctl").is_empty() && recorded(&sway, "alpheus-lock").is_empty() && recorded(&sway, "loginctl").is_empty(),
        "nothing else ran"
    );
}

/// Two requests on two connections, both written before either reply is read: the daemon gets the
/// second right behind the first, with no timing between them.
fn launcher_pair(sway: &Sway, a: &Request, b: &Request) -> (Reply, Reply) {
    let path = socket_path(&sway.runtime);
    let (mut first, mut second) = (UnixStream::connect(&path).unwrap(), UnixStream::connect(&path).unwrap());
    first.write_all(&encode_request(a)).unwrap();
    second.write_all(&encode_request(b)).unwrap();
    let read = |s: &mut UnixStream| {
        s.set_read_timeout(Some(DELAY)).unwrap();
        let mut bytes = Vec::new();
        s.read_to_end(&mut bytes).unwrap();
        alpheus_common::launcher_ipc::decode::decode_reply(&bytes).unwrap()
    };
    let (ra, rb) = (read(&mut first), read(&mut second));
    (ra, rb)
}

/// Waits until the power menu opened by the verb is on screen: its popup background fills a good
/// part of the area under the bar's right end (the verb anchors there, not under the button).
fn power_verb_drawn(sway: &Sway, d: &Daemon) {
    let bg = rgb(preset("catppuccin").unwrap().dark.popup_bg);
    let filled = |s: &Ppm| (29..80).flat_map(|y| (0..s.width).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(bg)).count() > 300;
    assert!(sway.wait_for_screen("HEADLESS-1", filled), "the power menu drawn: {:?}", d.log());
}

/// `--power` opens the menu under the bar's right end with the keyboard and no grab;
/// Enter (on its first row) runs Lock through the fake alpheus-lock; the verb again, past the debounce, closes it as
/// "popup closed (verb)"; with all four `[quick]` commands empty it is refused (exit 2's text).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn power_verb_opens_and_closes_the_menu() {
    let (sway, _hypr, d) = power_daemon("power-verb");
    // The press bind re-fired at once: ignored, the menu stays. Both requests are on the wire before
    // either reply is read, so the second reaches the daemon right behind the first whatever the
    // machine's speed (no timing assumption): the first opens, the second is inside its debounce.
    let (first, second) = launcher_pair(&sway, &Request::Power, &Request::Power);
    assert_eq!((first, second), (Reply::Done, Reply::Done));
    assert!(d.wait_for_count("power menu shown (lock reboot poweroff)", 1, DELAY), "{:?}", d.log());
    assert!(d.wait_for("power: toggle debounced", DELAY), "{:?}", d.log());
    assert_eq!(d.count("popup closed"), 0, "{:?}", d.log());
    power_verb_drawn(&sway, &d);
    keys(&sway, &["Return"]);
    assert!(wait_for_call(&sway, "alpheus-lock", "alpheus-lock "), "{:?} {:?}", recorded(&sway, "alpheus-lock"), d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "systemctl").is_empty(), "nothing else ran");
    assert_eq!(launcher(&sway, &Request::Power), Reply::Done);
    assert!(d.wait_for_count("power menu shown (lock reboot poweroff)", 2, DELAY), "{:?}", d.log());
    power_verb_drawn(&sway, &d);
    thread::sleep(Duration::from_millis(400)); // past the verb's own open's debounce
    assert_eq!(launcher(&sway, &Request::Power), Reply::Done);
    assert!(d.wait_for("popup closed (verb)", DELAY), "{:?}", d.log());
    assert_eq!(d.count("power menu shown"), 2, "closed, not reopened: {:?}", d.log());

    // Without `power` in `modules` (the default `[quick]` is enough), over an open launcher: the
    // launcher is closed as replaced, and only then does the menu open.
    let sway = Sway::start("power-verb-replaces", 1);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some("modules = [\"clock\"]\n"), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Power), Reply::Done);
    assert!(d.wait_for("launcher closed (replaced)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("power menu shown (lock reboot poweroff)", 1, DELAY), "{:?}", d.log());
    let log = d.log();
    let at = |what: &str| log.iter().position(|l| l.contains(what));
    assert!(at("launcher closed (replaced)") < at("power menu shown"), "closed first: {log:?}");

    let sway = Sway::start("power-verb-refused", 1);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let bar = "modules = [\"clock\"]\n[quick]\nlock = []\nlogout = []\nreboot = []\npoweroff = []\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(
        launcher(&sway, &Request::Power),
        Reply::Error("no power menu row is set ([quick] lock, logout, reboot, poweroff, or [[power.entry]])".into())
    );
    assert_eq!(d.count("power menu shown"), 0, "{:?}", d.log());
}

/// The timer chip: the first module of the bar, so cell 1 (≈ 8 to 16 px), as the power button alone.
const TIMER_AT: (u32, u32) = (12, 10);

/// The timer's bar (catppuccin dark) on a private session bus (the notifications tests need one):
/// `modules` as a TOML array, `[timer] sound` touching `<runtime>/rang` (coreutils' `touch`, a
/// private path), `extra` appended. Never the real state directory: `XDG_STATE_HOME` is the
/// runtime's.
fn timer_daemon(name: &str, modules: &str, extra: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    timer_daemon_in(name, modules, |_| extra.to_string())
}

/// `timer_daemon` with `extra` made from the running sway (its runtime directory, for a command
/// that must write inside it).
fn timer_daemon_in(name: &str, modules: &str, extra: impl Fn(&Sway) -> String) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    let bus = PrivateBus::start(name);
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    let toml = timer_toml(&sway, modules, &extra(&sway));
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300)); // configured and drawn
    (bus, sway, hypr, d)
}

/// The timer bar's `bar.toml`: `modules` (a TOML array), the sound touching `<runtime>/rang`, `extra`.
fn timer_toml(sway: &Sway, modules: &str, extra: &str) -> String {
    format!("modules = {modules}\n[timer]\nsound = [\"touch\", \"{}\"]\n{extra}", sway.runtime.join("rang").display())
}

/// `alpheus-launch <args>` against the daemon: its exit code, stdout and stderr.
fn timer_verb(sway: &Sway, args: &[&str]) -> (i32, String, String) {
    script(sway, args, "").join().unwrap()
}

/// Waits until the timer popup is on screen: its background fills a good part of the area under
/// the chip ("timer shown" is logged when the popup is asked for, before its first buffer).
fn timer_drawn(sway: &Sway, d: &Daemon) {
    let bg = rgb(preset("catppuccin").unwrap().dark.popup_bg);
    let filled = |s: &Ppm| (29..60).flat_map(|y| (14..60).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(bg)).count() > 300;
    assert!(sway.wait_for_screen("HEADLESS-1", filled), "the timer popup drawn: {:?}", d.log());
}

/// A shutdown whose end is inside its last minute warns at once (a critical bubble) and powers off
/// a minute after the warning, never before. The `[quick] poweroff` command is a `touch` of a file
/// in the test's own runtime directory: nothing real is ever powered off.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn shutdown_warns_then_runs_poweroff() {
    let (_bus, sway, _hypr, d) = timer_daemon_in("shutdown-warn", TIMER_END_MODULES, |s| {
        format!("[quick]\npoweroff = [\"touch\", \"{}\"]\n", s.runtime.join("off").display())
    });
    assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
    ready(&d);
    assert_eq!(timer_verb(&sway, &["--timer", "shutdown", "2s"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: shutdown scheduled (2 s)", DELAY), "{:?}", d.log());
    // The end is inside the last minute: the warning comes at once, as a sticky critical bubble.
    assert!(d.wait_for("timer: shutdown warning", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "{:?}", d.log());
    let file = std::fs::read_to_string(sway.runtime.join("state/alpheus/timer")).unwrap();
    assert!(file.starts_with("shutdown "), "kept in the state file: {file:?}");
    // Never at once: past the original end, still nothing.
    thread::sleep(Duration::from_secs(5));
    let shown = d.count("bubbles shown: 1");
    assert!(!sway.runtime.join("off").exists(), "powered off before its minute: {:?}", d.log());
    assert_eq!(d.count("timer: shutdown power off"), 0, "{:?}", d.log());
    // A minute after the warning it runs the command, once, and the file goes.
    assert!(d.wait_for("timer: shutdown power off", Duration::from_secs(75)), "{:?}", d.log());
    assert_eq!(d.count("could not start"), 0, "{:?}", d.log());
    wait_for_file(&sway.runtime.join("off"), DELAY);
    assert!(wait_until(|| !sway.runtime.join("state/alpheus/timer").exists()), "the state file goes with the end: {:?}", d.log());
    assert_eq!(d.count("timer: shutdown power off"), 1, "{:?}", d.log());
    // The command's end is heard and it was clean: nothing is said to the user but the warning.
    assert!(d.wait_for("timer: shutdown command ended", DELAY), "{:?}", d.log());
    assert_eq!(d.count("power off failed"), 0, "{:?}", d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("bubbles shown: 1"), shown, "no bubble after the warning's: {:?}", d.log());
}

/// A power off that does not happen must not vanish: the command ends with an error (a polkit
/// refusal, an inhibitor), or cannot start (a missing program), and a second critical bubble says
/// so after the warning's. The `[quick] poweroff` is `false`, or a program that is not there:
/// nothing real is ever powered off.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_failed_power_off_shows_a_critical_notice() {
    for (name, argv, line) in [
        ("shutdown-fails", "\"false\"", "timer: shutdown power off failed (exit 1)"),
        ("shutdown-missing", "\"/nonexistent/alpheus-test-off\"", "timer: shutdown power off could not start (not found)"),
    ] {
        let (_bus, sway, _hypr, d) = timer_daemon_in(name, TIMER_END_MODULES, |_| format!("[quick]\npoweroff = [{argv}]\n"));
        assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
        ready(&d);
        assert_eq!(timer_verb(&sway, &["--timer", "shutdown", "2s"]), (EXIT_OK, String::new(), String::new()));
        assert!(d.wait_for("bubbles shown: 1", DELAY), "the warning: {:?}", d.log());
        thread::sleep(Duration::from_secs(2));
        let shown = d.count("bubbles shown: 1");
        assert_eq!(d.count("power off"), 0, "never before its minute: {:?}", d.log());
        // A minute after the warning the command runs and fails; the user is told, once.
        assert!(d.wait_for(line, Duration::from_secs(75)), "{name}: {:?}", d.log());
        // The warning went with the power off, so the failure is the bubble that shows next.
        assert!(wait_until(|| d.count("bubbles shown: 1") > shown), "{name}: the failure is a bubble: {:?}", d.log());
        assert_eq!(d.count("not shown"), 0, "{name}: {:?}", d.log());
        assert!(!sway.runtime.join("state/alpheus/timer").exists(), "{name}: the shutdown is gone, not retried");
    }
}

/// A shutdown left on file with its end already past (the daemon started late, after a login or a
/// sleep) warns first, and the warning is a visible bubble: the check at load must wait for the
/// notification server to own its name instead of warning into the void. Nothing powers off before
/// the bubble, and the log never says the warning was not shown.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_past_shutdown_at_start_warns_with_a_bubble_before_any_power_off() {
    let (bus, sway, _hypr, mut d) = timer_daemon_in("shutdown-late", TIMER_END_MODULES, |s| {
        format!("[quick]\npoweroff = [\"touch\", \"{}\"]\n", s.runtime.join("off").display())
    });
    ready(&d);
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(DELAY), Some(0), "{:?}", d.log());
    // The file a previous session left: an end ten seconds ago, scheduled just now (after the boot).
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let dir = sway.runtime.join("state/alpheus");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::write(dir.join("timer"), format!("shutdown {} {now}", now - 10_000)).unwrap();
    let toml =
        timer_toml(&sway, TIMER_END_MODULES, &format!("[quick]\npoweroff = [\"touch\", \"{}\"]\n", sway.runtime.join("off").display()));
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("timer: shutdown restored", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "the warning must be seen: {:?}", d.log());
    assert_eq!(d.count("timer: shutdown power off"), 0, "no power off before the bubble: {:?}", d.log());
    assert_eq!(d.count("not shown"), 0, "{:?}", d.log());
    assert!(!sway.runtime.join("off").exists(), "{:?}", d.log());
}

/// A screen locker that stands in for the real one: an entry of the daemon's own fake `/proc`
/// (`[timer] proc_dir`, the harness's `timer-proc`), which the lookup reads instead of the machine's.
/// Returns the entry's folder; removing it is the unlock. No process runs, never the real locker.
fn fake_locker(sway: &Sway) -> PathBuf {
    let dir = sway.runtime.join("timer-proc/4242");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("comm"), "hyprlock\n").unwrap();
    // SAFETY: getuid(2) takes nothing and cannot fail.
    let uid = unsafe { libc::getuid() };
    std::fs::write(dir.join("status"), format!("Name:\thyprlock\nState:\tS (sleeping)\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n")).unwrap();
    dir
}

/// A shutdown that falls due while the session is locked gives no warning (it would sit under the
/// lock screen) and powers nothing off; once the locker is gone the warning comes, fresh, and the
/// power off a minute after it. The locker is an entry of the test's own fake `/proc` folder.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_shutdown_due_while_locked_waits_for_the_unlock_then_warns() {
    let (_bus, sway, _hypr, d) = timer_daemon_in("shutdown-locked", TIMER_END_MODULES, |s| {
        format!("[quick]\npoweroff = [\"touch\", \"{}\"]\n", s.runtime.join("off").display())
    });
    assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
    ready(&d);
    let locker = fake_locker(&sway);
    assert_eq!(timer_verb(&sway, &["--timer", "shutdown", "2s"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: shutdown scheduled (2 s)", DELAY), "{:?}", d.log());
    // Due at once (inside the last minute), and held: no warning, no bubble, nothing powered off.
    assert!(d.wait_for("timer: shutdown waits for the unlock", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(5));
    assert_eq!(d.count("timer: shutdown warning"), 0, "no warning under the lock: {:?}", d.log());
    assert_eq!(d.count("bubbles shown"), 0, "{:?}", d.log());
    assert!(!sway.runtime.join("off").exists(), "{:?}", d.log());
    assert!(std::fs::read_to_string(sway.runtime.join("state/alpheus/timer")).unwrap().starts_with("shutdown "), "still pending");
    // The unlock: the locker ends. The check that comes next warns, fresh. The last real look was
    // before the sleep above, and a held step is looked at again a minute after it at the latest
    // (`HELD_RECHECK`, whatever the clock's tick answered from the memo meanwhile): at most 55 s
    // from here, so 75 s is that and 20 s of a loaded runner's margin.
    std::fs::remove_dir_all(&locker).unwrap();
    assert!(d.wait_for("timer: shutdown goes on after the unlock", Duration::from_secs(75)), "{:?}", d.log());
    assert!(d.wait_for("timer: shutdown warning", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "{:?}", d.log());
    assert_eq!(d.count("timer: shutdown power off"), 0, "the warning comes first: {:?}", d.log());
    assert!(!sway.runtime.join("off").exists(), "{:?}", d.log());
}

/// With no `[quick] poweroff` command the shutdown verb is refused (an error, named) and nothing is
/// scheduled; the cancel stays harmless.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_shutdown_is_refused_without_a_poweroff_command() {
    let (_bus, sway, _hypr, d) = timer_daemon("shutdown-nocmd", TIMER_END_MODULES, "[quick]\npoweroff = []\n");
    ready(&d);
    let (code, out, err) = timer_verb(&sway, &["--timer", "shutdown", "30m"]);
    assert_eq!((code, out.as_str()), (EXIT_ERROR, ""), "{err}");
    assert!(err.contains("no [quick] poweroff command is set"), "{err}");
    assert!(!sway.runtime.join("state/alpheus/timer").exists(), "nothing scheduled");
    assert_eq!(d.count("timer: shutdown scheduled"), 0, "{:?}", d.log());
}

/// A shutdown and a timer coexist: starting and stopping the timer leaves the shutdown on file,
/// and cancelling the shutdown leaves the timer.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_shutdown_and_a_timer_run_side_by_side() {
    let (_bus, sway, _hypr, d) = timer_daemon_in("shutdown-both", TIMER_END_MODULES, |s| {
        format!("[quick]\npoweroff = [\"touch\", \"{}\"]\n", s.runtime.join("off").display())
    });
    ready(&d);
    let file = || std::fs::read_to_string(sway.runtime.join("state/alpheus/timer")).unwrap_or_default();
    assert_eq!(timer_verb(&sway, &["--timer", "shutdown", "2h"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: shutdown scheduled (120 min)", DELAY), "{:?}", d.log());
    assert_eq!(timer_verb(&sway, &["--timer", "pomodoro"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: pomodoro started", DELAY), "{:?}", d.log());
    let both = file();
    assert!(both.contains("pomodoro running ") && both.contains("shutdown "), "both on file: {both:?}");
    assert_eq!(timer_verb(&sway, &["--timer", "stop"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: stopped", DELAY), "{:?}", d.log());
    let only = file();
    assert!(only.starts_with("shutdown ") && !only.contains("pomodoro"), "the shutdown survives the stop: {only:?}");
    assert_eq!(timer_verb(&sway, &["--timer", "start", "30m"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: countdown started (30 min)", DELAY), "{:?}", d.log());
    assert_eq!(timer_verb(&sway, &["--timer", "shutdown-cancel"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: shutdown cancelled", DELAY), "{:?}", d.log());
    let timer_only = file();
    assert!(timer_only.starts_with("countdown running ") && !timer_only.contains("shutdown"), "{timer_only:?}");
    // Nothing pending: the cancel has nothing to act on, and says so.
    assert_eq!(timer_verb(&sway, &["--timer", "shutdown-cancel"]), (EXIT_OK, String::new(), String::new()));
    assert!(d.wait_for("timer: nothing to shutdown-cancel", DELAY), "{:?}", d.log());
}

/// Each test gives its compositor a name, and the name picks its runtime directory
/// (`alpheus-it-<pid>-<name>`): two tests sharing one would remove each other's directory and
/// fight over the same sockets when run in parallel. Not ignored: it only reads this file.
#[test]
fn every_test_compositor_has_its_own_name() {
    // The root above this test (its own list of starters is not a test's name) and every module.
    let sources = [
        include_str!("headless_session.rs").split("fn every_test_compositor_has_its_own_name").next().unwrap_or(""),
        include_str!("headless_session/auto.rs"),
        include_str!("headless_session/bar_shapes.rs"),
        include_str!("headless_session/bluetooth.rs"),
        include_str!("headless_session/captures.rs"),
        include_str!("headless_session/center.rs"),
        include_str!("headless_session/clipboard.rs"),
        include_str!("headless_session/displays_hooks.rs"),
        include_str!("headless_session/failed_units.rs"),
        include_str!("headless_session/harness.rs"),
        include_str!("headless_session/launcher.rs"),
        include_str!("headless_session/media.rs"),
        include_str!("headless_session/menus.rs"),
        include_str!("headless_session/notes.rs"),
        include_str!("headless_session/notes_tabs.rs"),
        include_str!("headless_session/notifications.rs"),
        include_str!("headless_session/osd.rs"),
        include_str!("headless_session/quick.rs"),
        include_str!("headless_session/resources_privacy.rs"),
        include_str!("headless_session/shared.rs"),
        include_str!("headless_session/shield.rs"),
        include_str!("headless_session/site_shots.rs"),
        include_str!("headless_session/sources_and_backends.rs"),
        include_str!("headless_session/theme.rs"),
        include_str!("headless_session/timer.rs"),
        include_str!("headless_session/tools.rs"),
        include_str!("headless_session/tray.rs"),
        include_str!("headless_session/wallpaper.rs"),
    ];
    // A module left out of the list above would escape the check without a word.
    let modules = include_str!("headless_session.rs").matches("#[path = \"headless_session/").count();
    assert_eq!(sources.len() - 1, modules, "every module of the root is in the list above");
    let starters = [
        "Sway::start(",
        "compositor(",
        "boot(",
        "tray_bar(",
        "menu_bar(",
        "clock_bar(",
        "theme_bar(",
        "shape_bar(",
        "media_daemon(",
        "timer_daemon(",
    ];
    let mut names = Vec::new();
    for source in sources {
        for starter in starters {
            for (at, _) in source.match_indices(starter) {
                let rest = &source[at + starter.len()..];
                if let Some(name) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                    names.push(name);
                }
            }
        }
    }
    assert!(names.len() > 50, "the scan finds the tests' names: {}", names.len());
    names.sort_unstable();
    let shared: Vec<_> = names.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect();
    assert!(shared.is_empty(), "compositor names used by two tests: {shared:?}");
}
